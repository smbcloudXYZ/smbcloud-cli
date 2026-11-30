//! Browser sign-in to Onde Inference for `smb agent`.
//!
//! The alternative to pasting `app-id:app-secret` into a terminal, and the only sign-in an editor
//! without terminal auth (Android Studio) can start. The agent opens ondeinference.com/connect,
//! the person signs in, picks an org and an app and presses Connect, and a one-time code comes
//! back to a loopback listener here. PKCE (RFC 7636) proves the code belongs to this process, so
//! the app key never travels in a URL: it is swapped for the code at onde-cloud's
//! `POST /v1/cli/token`.
//!
//! The same flow as Onde Code's, with this agent's name. Moving it into `ed-acp`, so the agents
//! share one copy, is a follow-up.

use {
    base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _},
    ed_acp::LlmConfig,
    serde::Deserialize,
    sha2::{Digest, Sha256},
    std::{
        io::{Read, Write},
        net::TcpListener,
        path::Path,
        time::{Duration, Instant},
    },
};

/// How long to hold the loopback listener open waiting for the browser. The code itself lives
/// five minutes server-side from the moment Connect is pressed.
const CALLBACK_TIMEOUT: Duration = Duration::from_secs(300);

const DEFAULT_WEB_URL: &str = "https://ondeinference.com";
const DEFAULT_CLOUD_URL: &str = "https://cloud.ondeinference.com/v1";

/// How this agent names itself to the connect page.
const CLIENT: &str = "smb";
const AGENT_NAME: &str = "the smbCloud agent";

/// The variables a sign-in writes and a sign-out removes.
pub const SESSION_VARS: [&str; 3] = ["SMB_AGENT_PROVIDER", "ONDE_API_KEY", "SMB_AGENT_MODEL"];

fn env_url(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|url| url.trim().trim_end_matches('/').to_string())
        .filter(|url| !url.is_empty())
}

/// Where the connect page lives: `ONDE_WEB_URL`, else ondeinference.com.
fn web_base() -> String {
    env_url("ONDE_WEB_URL").unwrap_or_else(|| DEFAULT_WEB_URL.to_string())
}

/// The inference API root, the same one chat requests go to. It carries the `/v1`.
fn cloud_base() -> String {
    env_url("SMB_AGENT_BASE_URL")
        .or_else(|| env_url("ONDE_BASE_URL"))
        .unwrap_or_else(|| DEFAULT_CLOUD_URL.to_string())
}

/// What onde-cloud hands over for a one-time code.
#[derive(Debug, Clone, Deserialize)]
pub struct Grant {
    /// The app key, `app-id:app-secret`. The answer also carries the user's Onde session token,
    /// which this agent has no use for and so never reads or stores.
    pub key: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub org: Option<Named>,
    #[serde(default)]
    pub app: Option<Named>,
    /// The models the app may use; empty means every model.
    #[serde(default)]
    pub cloud_models: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

impl Grant {
    /// "you@example.com (app My App)", for the terminal and the log.
    pub fn describe(&self) -> String {
        let who = self.email.as_deref().unwrap_or("an Onde account");
        match &self.app {
            Some(app) => format!("{who} (app {})", app.name),
            None => who.to_string(),
        }
    }
}

/// An authorization in flight: the URL to send the browser to, and what is needed to redeem the
/// code that comes back.
pub struct Flow {
    authorize_url: String,
    redirect_uri: String,
    token_url: String,
    verifier: String,
    state: String,
    listener: TcpListener,
}

impl Flow {
    /// The URL the person needs to visit. Worth printing even when it was opened here: the browser
    /// launched is not always the one they are signed in to.
    pub fn authorize_url(&self) -> &str {
        &self.authorize_url
    }
}

/// Start a loopback authorization on a port the system picks (RFC 8252 §7.3).
pub fn begin() -> Result<Flow, String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|error| format!("could not open a local port for the sign-in: {error}"))?;
    build_flow(
        &web_base(),
        &format!("{}/cli/token", cloud_base()),
        listener,
    )
}

fn build_flow(web: &str, token_url: &str, listener: TcpListener) -> Result<Flow, String> {
    let port = listener
        .local_addr()
        .map_err(|error| format!("could not read the local port: {error}"))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let verifier = random_token()?;
    let state = random_token()?;
    let authorize_url = format!(
        "{web}/connect?redirect_uri={}&state={}&code_challenge={}&client={CLIENT}",
        percent_encode(&redirect_uri),
        percent_encode(&state),
        percent_encode(&code_challenge(&verifier)),
    );
    Ok(Flow {
        authorize_url,
        redirect_uri,
        token_url: token_url.to_string(),
        verifier,
        state,
        listener,
    })
}

/// Hand the URL to the system browser. Best effort: a headless box has nothing to open, and the
/// URL can still be visited by hand.
pub fn open_browser(url: &str) -> bool {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(url);
        command
    };
    #[cfg(target_os = "windows")]
    let mut command = {
        // `start` is a cmd builtin, and its first quoted argument is the window title.
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", "start", "", url]);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url);
        command
    };
    command
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Wait for the browser, swap the code for the grant and hand it to `store`. The browser tab is
/// answered only once `store` has settled, so it never reports a connection that failed.
pub async fn complete_loopback(
    flow: Flow,
    store: impl FnOnce(&Grant) -> Result<(), String>,
) -> Result<Grant, String> {
    complete_loopback_within(flow, CALLBACK_TIMEOUT, store).await
}

async fn complete_loopback_within(
    flow: Flow,
    timeout: Duration,
    store: impl FnOnce(&Grant) -> Result<(), String>,
) -> Result<Grant, String> {
    let Flow {
        redirect_uri,
        token_url,
        verifier,
        state,
        listener,
        ..
    } = flow;
    // The wait is minutes long, so it must not sit on an async worker.
    let (code, mut stream) =
        tokio::task::spawn_blocking(move || wait_for_code(listener, &state, timeout))
            .await
            .map_err(|error| format!("sign-in was interrupted: {error}"))??;

    let result = match exchange(&token_url, &code, &verifier, &redirect_uri).await {
        Ok(grant) => store(&grant).map(|()| grant),
        Err(reason) => Err(reason),
    };
    match &result {
        Ok(_) => respond(
            &mut stream,
            &format!("Connected to {AGENT_NAME}"),
            "You can close this tab.",
        ),
        Err(_) => respond(
            &mut stream,
            "Sign-in did not complete",
            "Go back to your editor or terminal and try again.",
        ),
    }
    result
}

/// Accept connections until one carries our callback. Anything else on the port (a favicon
/// request, a probe) is answered and ignored. The matching connection is returned unanswered.
fn wait_for_code(
    listener: TcpListener,
    expected_state: &str,
    timeout: Duration,
) -> Result<(String, std::net::TcpStream), String> {
    let deadline = Instant::now() + timeout;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("could not watch for the browser: {error}"))?;

    'connections: loop {
        if Instant::now() >= deadline {
            return Err("timed out waiting for the browser".to_string());
        }
        let mut stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            Err(error) => return Err(format!("could not accept the browser: {error}")),
        };
        stream
            .set_nonblocking(false)
            .map_err(|error| format!("could not read the browser callback: {error}"))?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        stream
            .set_read_timeout(Some(
                remaining.clamp(Duration::from_millis(1), Duration::from_secs(5)),
            ))
            .map_err(|error| format!("could not read the browser callback: {error}"))?;

        // Read through the end of the request line; one read may return part of it.
        let mut buffer = [0_u8; 4096];
        let mut read = 0;
        while read < buffer.len() {
            match stream.read(&mut buffer[read..]) {
                Ok(0) => break,
                Ok(count) => {
                    read += count;
                    if buffer[..read].windows(2).any(|window| window == b"\r\n") {
                        break;
                    }
                }
                Err(error) => {
                    tracing::debug!("could not read a browser callback: {error}");
                    respond(&mut stream, "Nothing to do here", "");
                    continue 'connections;
                }
            }
        }
        let request = String::from_utf8_lossy(&buffer[..read]);
        let Some(target) = request
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
        else {
            respond(&mut stream, "Nothing to do here", "");
            continue;
        };
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        if path != "/callback" {
            respond(&mut stream, "Nothing to do here", "");
            continue;
        }
        let (mut code, mut state, mut error) = (None, None, None);
        for (key, value) in parse_query(query) {
            match key.as_str() {
                "code" => code = Some(value),
                "state" => state = Some(value),
                "error" => error = Some(value),
                _ => {}
            }
        }
        // The state proves this callback answers the flow started here, not a link someone
        // else sent to this browser.
        if state.as_deref() != Some(expected_state) {
            respond(
                &mut stream,
                "Sign-in didn't match",
                "That sign-in was not started by this agent.",
            );
            return Err("the sign-in response did not match this request".to_string());
        }
        if let Some(error) = error {
            respond(&mut stream, "Sign-in cancelled", "You can close this tab.");
            return Err(format!("sign-in was declined ({error})"));
        }
        let Some(code) = code else {
            respond(&mut stream, "Nothing to do here", "");
            continue;
        };
        return Ok((code, stream));
    }
}

/// Trade the one-time code and its verifier for the grant.
async fn exchange(
    token_url: &str,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<Grant, String> {
    let response = reqwest::Client::new()
        .post(token_url)
        .json(&serde_json::json!({
            "code": code,
            "code_verifier": verifier,
            "redirect_uri": redirect_uri,
        }))
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|error| format!("could not reach Onde Inference: {}", error.without_url()))?;
    let status = response.status();
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|_| format!("unexpected response from Onde Inference ({status})"))?;
    if !status.is_success() {
        let detail = body
            .get("error_description")
            .or_else(|| body.get("error"))
            .and_then(|value| value.as_str())
            .unwrap_or("the code could not be exchanged");
        return Err(format!("sign-in failed: {detail}"));
    }
    let grant: Grant = serde_json::from_value(body)
        .map_err(|error| format!("unexpected response from Onde Inference: {error}"))?;
    if grant.key.trim().is_empty() {
        return Err("Onde Inference returned no key".to_string());
    }
    Ok(grant)
}

/// The model to store: `preferred` when the app may use it, else the app's first model.
pub fn pick_model(grant: &Grant, preferred: &str) -> String {
    if grant.cloud_models.is_empty() || grant.cloud_models.iter().any(|model| model == preferred) {
        preferred.to_string()
    } else {
        grant.cloud_models[0].clone()
    }
}

/// Store the grant in `dir`: the key in the `env` file, next to whatever else it holds, and who
/// signed in in `session.json`. Both readable by the owner only.
pub fn save_grant_in(dir: &Path, grant: &Grant, preferred_model: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let env_path = dir.join("env");
    let existing = std::fs::read_to_string(&env_path).unwrap_or_default();
    let vars = [
        ("SMB_AGENT_PROVIDER".to_string(), "onde".to_string()),
        ("ONDE_API_KEY".to_string(), grant.key.clone()),
        (
            "SMB_AGENT_MODEL".to_string(),
            pick_model(grant, preferred_model),
        ),
    ];
    write_private(&env_path, &ed_acp::cli::with_vars(&existing, &vars))?;
    let session = serde_json::json!({
        "email": grant.email,
        "org": grant.org,
        "app": grant.app,
    });
    write_private(&dir.join("session.json"), &session.to_string())
}

/// Remove what a sign-in stored from `dir`, keeping any other line of the `env` file.
pub fn forget_in(dir: &Path) -> std::io::Result<()> {
    let env_path = dir.join("env");
    if let Ok(existing) = std::fs::read_to_string(&env_path) {
        let rest = without_vars(&existing, &SESSION_VARS);
        if rest.trim().is_empty() {
            std::fs::remove_file(&env_path)?;
        } else {
            write_private(&env_path, &rest)?;
        }
    }
    match std::fs::remove_file(dir.join("session.json")) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// `env` file content without the lines that set any of `names`. Lines are read the way
/// `ed-acp` loads them, so a hand-written `NAME = value` is removed too.
fn without_vars(existing: &str, names: &[&str]) -> String {
    let mut out = existing
        .lines()
        .filter(|line| {
            let line = line.trim();
            let line = line.strip_prefix("export ").unwrap_or(line);
            !line
                .split_once('=')
                .is_some_and(|(key, _)| names.contains(&key.trim()))
        })
        .collect::<Vec<_>>()
        .join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Write `contents` to `path`, created with mode 0600 so a key is never readable by others,
/// not even briefly.
fn write_private(path: &Path, contents: &str) -> std::io::Result<()> {
    #[cfg(unix)]
    let mut file = {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        // `mode` only applies on creation; an older file may be wider.
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        file
    };
    #[cfg(not(unix))]
    let mut file = std::fs::File::create(path)?;
    file.write_all(contents.as_bytes())
}

/// Whether the endpoint accepts the stored key. `GET /models` checks it without running a model.
pub async fn key_is_valid(config: &LlmConfig) -> bool {
    let Some(key) = &config.api_key else {
        return false;
    };
    match reqwest::Client::new()
        .get(format!("{}/models", config.base_url))
        .bearer_auth(key)
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        Ok(response) => response.status().is_success(),
        Err(error) => {
            tracing::warn!("could not check the stored key: {}", error.without_url());
            false
        }
    }
}

/// The page the browser lands on. Self-contained, because it is served from the loopback address
/// and must not fetch anything. Title and hint are constants, so nothing needs escaping.
fn page(title: &str, hint: &str) -> String {
    let hint = if hint.is_empty() {
        String::new()
    } else {
        format!("<p>{hint}</p>")
    };
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{title}</title><style>\
         :root{{color-scheme:light dark}}\
         body{{margin:0;height:100vh;display:flex;align-items:center;justify-content:center;\
         font-family:-apple-system,BlinkMacSystemFont,\"Segoe UI\",Roboto,sans-serif}}\
         main{{text-align:center;padding:0 24px}}\
         h1{{margin:0;font-size:16px;font-weight:500}}\
         p{{margin:6px 0 0;font-size:13px;opacity:.65}}\
         </style></head><body><main><h1>{title}</h1>{hint}</main></body></html>"
    )
}

fn respond(stream: &mut std::net::TcpStream, title: &str, hint: &str) {
    let body = page(title, hint);
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    // The browser may already have gone away; there is nobody left to tell.
    if let Err(error) = stream
        .write_all(response.as_bytes())
        .and_then(|()| stream.flush())
    {
        tracing::debug!("could not answer the browser: {error}");
    }
}

/// 32 random bytes as base64url without padding, for the PKCE verifier and the state.
pub fn random_token() -> Result<String, String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| format!("no randomness available: {error}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// S256: base64url(sha256(verifier)), unpadded.
fn code_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// Escape everything outside the unreserved set, which is stricter than needed and never wrong.
fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(key), percent_decode(value))
        })
        .collect()
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let escaped = (byte == b'%')
            .then(|| bytes.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (escaped, byte) {
            (Some(decoded), _) => {
                out.push(decoded);
                index += 3;
            }
            (None, b'+') => {
                out.push(b' ');
                index += 1;
            }
            (None, byte) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use {super::*, std::net::TcpStream};

    fn flow() -> Flow {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
        build_flow(
            "https://web.example",
            "http://127.0.0.1:1/v1/cli/token",
            listener,
        )
        .expect("flow")
    }

    fn query_value(url: &str, name: &str) -> String {
        let query = url.split_once('?').expect("query").1;
        parse_query(query)
            .into_iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
            .expect(name)
    }

    fn grant(models: &[&str]) -> Grant {
        Grant {
            key: "app-1:secret".into(),
            email: Some("someone@example.test".into()),
            org: None,
            app: Some(Named {
                id: "a".into(),
                name: "Laptop".into(),
            }),
            cloud_models: models.iter().map(|model| model.to_string()).collect(),
        }
    }

    /// Plays the browser: one request to the loopback listener, returns the page.
    fn visit(port: u16, target: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        write!(stream, "GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").expect("write");
        let mut page = String::new();
        stream.read_to_string(&mut page).ok();
        page
    }

    #[test]
    fn the_authorize_url_names_this_agent_and_a_loopback_callback() {
        let flow = flow();
        let url = flow.authorize_url();

        assert!(url.starts_with("https://web.example/connect?"), "{url}");
        assert!(query_value(url, "redirect_uri").starts_with("http://127.0.0.1:"));
        assert!(query_value(url, "redirect_uri").ends_with("/callback"));
        assert_eq!(query_value(url, "client"), "smb");
        assert_eq!(query_value(url, "state"), flow.state);
        let challenge = query_value(url, "code_challenge");
        assert_eq!(challenge.len(), 43);
        assert_eq!(challenge, code_challenge(&flow.verifier));
        assert!(!url.contains(&flow.verifier), "the verifier stays here");
    }

    #[test]
    fn a_stray_request_is_ignored_and_the_callback_returns_the_code() {
        let flow = flow();
        let port = flow.listener.local_addr().unwrap().port();
        let state = flow.state.clone();
        let browser = std::thread::spawn(move || {
            assert!(visit(port, "/favicon.ico").contains("Nothing to do here"));
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(
                stream,
                "GET /callback?code=abc%2Bd&state={state} HTTP/1.1\r\n\r\n"
            )
            .unwrap();
            stream
        });

        let (code, _) =
            wait_for_code(flow.listener, &flow.state, Duration::from_secs(5)).expect("code");

        assert_eq!(code, "abc+d");
        drop(browser.join());
    }

    #[test]
    fn a_callback_for_another_request_is_refused() {
        let flow = flow();
        let port = flow.listener.local_addr().unwrap().port();
        let browser = std::thread::spawn(move || visit(port, "/callback?code=abc&state=forged"));

        let refused = wait_for_code(flow.listener, &flow.state, Duration::from_secs(5));

        assert!(refused.is_err());
        assert!(browser.join().unwrap().contains("didn't match"));
    }

    #[test]
    fn a_declined_sign_in_says_so() {
        let flow = flow();
        let port = flow.listener.local_addr().unwrap().port();
        let state = flow.state.clone();
        std::thread::spawn(move || visit(port, &format!("/callback?error=denied&state={state}")));

        let declined = wait_for_code(flow.listener, &flow.state, Duration::from_secs(5));

        assert_eq!(declined.err().unwrap(), "sign-in was declined (denied)");
    }

    #[test]
    fn nobody_coming_back_times_out() {
        let flow = flow();
        let waited = wait_for_code(flow.listener, &flow.state, Duration::from_millis(200));
        assert_eq!(waited.err().unwrap(), "timed out waiting for the browser");
    }

    #[test]
    fn the_stored_model_is_one_the_app_may_use() {
        assert_eq!(pick_model(&grant(&[]), "onde-kkk"), "onde-kkk");
        assert_eq!(
            pick_model(&grant(&["onde-fast", "onde-kkk"]), "onde-kkk"),
            "onde-kkk"
        );
        assert_eq!(pick_model(&grant(&["onde-fast"]), "onde-kkk"), "onde-fast");
    }

    #[test]
    fn a_sign_in_is_stored_privately_and_forgotten_without_touching_other_lines() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("env"),
            "SMB_AGENT_YOLO=1\nONDE_API_KEY=old:key\n",
        )
        .unwrap();

        save_grant_in(dir.path(), &grant(&["onde-fast"]), "onde-kkk").unwrap();

        let env = std::fs::read_to_string(dir.path().join("env")).unwrap();
        assert!(env.contains("SMB_AGENT_YOLO=1\n"));
        assert!(env.contains("ONDE_API_KEY=app-1:secret\n"));
        assert!(!env.contains("old:key"));
        assert!(env.contains("SMB_AGENT_PROVIDER=onde\n"));
        assert!(env.contains("SMB_AGENT_MODEL=onde-fast\n"));
        let session = std::fs::read_to_string(dir.path().join("session.json")).unwrap();
        assert!(session.contains("Laptop") && !session.contains("secret"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for file in ["env", "session.json"] {
                let mode = std::fs::metadata(dir.path().join(file))
                    .unwrap()
                    .permissions()
                    .mode();
                assert_eq!(mode & 0o777, 0o600, "{file}");
            }
        }

        forget_in(dir.path()).unwrap();

        assert_eq!(
            std::fs::read_to_string(dir.path().join("env")).unwrap(),
            "SMB_AGENT_YOLO=1\n"
        );
        assert!(!dir.path().join("session.json").exists());
        forget_in(dir.path()).unwrap();
    }

    #[test]
    fn forgetting_the_only_lines_removes_the_file() {
        let dir = tempfile::tempdir().unwrap();
        save_grant_in(dir.path(), &grant(&[]), "onde-kkk").unwrap();

        forget_in(dir.path()).unwrap();

        assert!(!dir.path().join("env").exists());
    }

    #[test]
    fn forgetting_removes_hand_written_lines_that_ed_would_still_load() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("env"),
            "ONDE_API_KEY = spaced:key\n\
             export  SMB_AGENT_MODEL\t=onde-fast\n  \
             export SMB_AGENT_PROVIDER= onde\n\
             ONDE_API_KEY_OLD=kept\n\
             # ONDE_API_KEY=commented\n",
        )
        .unwrap();

        forget_in(dir.path()).unwrap();

        assert_eq!(
            std::fs::read_to_string(dir.path().join("env")).unwrap(),
            "ONDE_API_KEY_OLD=kept\n# ONDE_API_KEY=commented\n"
        );
    }

    #[test]
    fn query_values_round_trip() {
        let value = "http://127.0.0.1:1/callback?a=b c&d";
        let decoded = parse_query(&format!("x={}", percent_encode(value)));
        assert_eq!(decoded, vec![("x".to_string(), value.to_string())]);
        assert_eq!(percent_decode("%zz%4"), "%zz%4");
    }
}
