//! The ACP v1 conformance suite from `ed-acp-testkit`, run against the real `smb agent --acp`, plus
//! the checks for smb's own built-in smbCloud tools.
//!
//! Needs the feature that builds the test MCP server:
//! `cargo test -p smbcloud-cli --features acp-conformance --test acp_conformance`

#![cfg(feature = "acp-conformance")]

use {
    ed_acp_testkit::{mock, temp_dir, Env, Perm, Raw, Step, Target},
    serde_json::json,
    std::{
        collections::HashMap,
        path::Path,
        sync::{Arc, Mutex},
    },
    tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    },
};

/// The workspace tools: the smbCloud server is switched off, so these are all there is.
const BASE_TOOL_COUNT: usize = 5;

const OWN_PROVIDER: &str = "SMB_AGENT_PROVIDER";
const SMBCLOUD_SWITCH: &str = "SMB_AGENT_MCP_SMBCLOUD";

fn target() -> Target {
    Target {
        // The testkit launches `<bin> --acp`; this wrapper turns that into `smb agent --acp`.
        bin: env!("CARGO_BIN_EXE_smb-acp-test-agent").into(),
        name: "smb",
        env_prefix: "SMB_AGENT",
        mcp_stub: env!("CARGO_BIN_EXE_smb-acp-mcp-stub").into(),
        base_tool_count: BASE_TOOL_COUNT,
        env: vec![
            (SMBCLOUD_SWITCH.into(), "off".into()),
            // The suite tests the own-key path; the smbCloud session is tested below.
            (OWN_PROVIDER.into(), "onde".into()),
        ],
    }
}

ed_acp_testkit::conformance_suite!(target);

#[tokio::test]
async fn smbcloud_reads_run_unasked_and_deletes_ask_first() {
    let data = temp_dir("smb-data");
    let work = temp_dir("smb-work");
    let (url, stats) = mock(vec![
        Step::ToolCall {
            name: "mcp__smbcloud__project_list",
            arguments: json!({}),
        },
        Step::ToolCall {
            name: "mcp__smbcloud__project_delete",
            arguments: json!({"id": "1"}),
        },
        Step::Final("done"),
    ])
    .await;
    let mut environment = target().env(&data, &url);
    environment.unset(SMBCLOUD_SWITCH);
    // An empty home, so the tools find no smbCloud login and never reach the real API.
    environment.set("HOME", data.display().to_string());
    let mut agent = Raw::spawn(&environment);
    agent.perm = Perm::Reject;
    agent.initialize().await;
    let session = agent.new_session(&work, json!([])).await;

    agent.text_prompt(&session, "Delete project 1.").await;

    assert_eq!(agent.permissions.len(), 1, "{:?}", agent.permissions);
    assert!(agent.permissions[0].to_string().contains("project_delete"));
    let payloads = stats.payloads.lock().expect("mock payloads").clone();
    let offered = payloads[0]["tools"].to_string();
    assert!(offered.contains("mcp__smbcloud__deploy"), "{offered}");
    let results = payloads.last().expect("a completion request")["messages"].to_string();
    assert!(results.contains("smb login"), "{results}");
    agent.finish().await;
}

/// An agent with no provider chosen, so it uses the smbCloud session of `home`. `ONDE_API_KEY`
/// and `SMB_AGENT_BASE_URL` stay set, as they would be for someone who also uses other tools.
fn smbcloud_session(home: &Path, inference_url: &str, stray_url: &str) -> Env {
    let mut environment = target().env(home, stray_url);
    environment.unset(OWN_PROVIDER);
    environment.unset("SMB_AGENT_MODEL");
    environment.set("HOME", home.display().to_string());
    environment.set("ENVIRONMENT", "dev");
    environment.set("SMB_AGENT_CLOUD_URL", inference_url);
    environment
}

/// `Authorization` by path.
type Seen = Arc<Mutex<HashMap<String, String>>>;

/// Answers every request as smbCloud inference would and records what it was sent.
async fn inference_stub() -> (String, Seen) {
    let seen = Seen::default();
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    let recorded = Arc::clone(&seen);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let seen = Arc::clone(&recorded);
            tokio::spawn(async move {
                let request = read_request(&mut socket).await;
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let authorization = request
                    .lines()
                    .find_map(|line| line.strip_prefix("authorization: "))
                    .unwrap_or_default();
                seen.lock()
                    .expect("seen")
                    .insert(path.to_string(), authorization.to_string());
                let (kind, body) = if path.ends_with("/models") {
                    let models = json!({ "object": "list",
                        "data": [{ "id": "onde-balanced", "object": "model" }] });
                    ("application/json", models.to_string())
                } else {
                    let chunk = json!({ "choices": [{ "index": 0, "finish_reason": "stop",
                        "delta": { "content": "hello" } }] });
                    (
                        "text/event-stream",
                        format!("data: {chunk}\n\ndata: [DONE]\n\n"),
                    )
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n\
                     connection: close\r\n\r\n",
                    body.len()
                );
                socket
                    .write_all(format!("{head}{body}").as_bytes())
                    .await
                    .expect("answer");
            });
        }
    });
    (format!("http://{address}/v1/agent"), seen)
}

/// The head of a request, once its whole body has arrived.
async fn read_request(socket: &mut TcpStream) -> String {
    let mut bytes = Vec::new();
    let mut buffer = [0; 8192];
    loop {
        let read = socket.read(&mut buffer).await.expect("read");
        bytes.extend_from_slice(buffer.get(..read).unwrap_or_default());
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .and_then(|length| length.parse::<usize>().ok())
                .unwrap_or(0);
            if body.len() >= length || read == 0 {
                return head.to_string();
            }
        }
        if read == 0 {
            return text;
        }
    }
}

#[tokio::test]
async fn a_signed_in_user_needs_no_key_and_their_token_goes_nowhere_else() {
    let home = temp_dir("smb-home");
    let work = temp_dir("smb-work");
    let token = home.join(".smb-dev/token");
    std::fs::create_dir_all(home.join(".smb-dev")).expect("state directory");
    std::fs::write(&token, "Bearer account-token\n").expect("token");
    let (inference_url, seen) = inference_stub().await;
    let (stray_url, stray) = mock(vec![Step::Final("wrong endpoint")]).await;
    let mut agent = Raw::spawn(&smbcloud_session(&home, &inference_url, &stray_url));
    agent.initialize().await;

    let session = agent.new_session(&work, json!([])).await;
    let answer = agent.text_prompt(&session, "hi").await;

    assert_eq!(answer["stopReason"], "end_turn");
    let requests = seen.lock().expect("seen").clone();
    for path in ["/v1/agent/models", "/v1/agent/chat/completions"] {
        assert_eq!(
            requests.get(path).map(String::as_str),
            Some("Bearer account-token"),
            "{path}: {requests:?}"
        );
    }
    assert!(stray.payloads.lock().expect("mock payloads").is_empty());

    // Logging out of the agent ends the session without a restart.
    agent.ok("logout", json!({})).await;
    assert!(!token.exists());
    let error = agent
        .call("session/new", json!({"cwd": work, "mcpServers": []}))
        .await
        .expect_err("signed out");
    assert_eq!(error["code"], -32000);
    agent.finish().await;
}

#[tokio::test]
async fn signed_out_says_how_to_sign_in_and_ignores_a_stray_key() {
    let home = temp_dir("smb-home");
    let work = temp_dir("smb-work");
    let (inference_url, seen) = inference_stub().await;
    let (stray_url, stray) = mock(vec![Step::Final("wrong endpoint")]).await;
    let mut agent = Raw::spawn(&smbcloud_session(&home, &inference_url, &stray_url));
    let hello = agent.initialize().await;
    assert_eq!(hello["authMethods"][0]["id"], "smbcloud");

    let error = agent
        .call("session/new", json!({"cwd": work, "mcpServers": []}))
        .await
        .expect_err("signed out");
    assert_eq!(error["code"], -32000);
    let error = agent
        .call("authenticate", json!({"methodId": "smbcloud"}))
        .await
        .expect_err("nothing to sign in with");
    assert!(error.to_string().contains("smb login"), "{error}");
    assert!(seen.lock().expect("seen").is_empty());
    assert!(stray.payloads.lock().expect("mock payloads").is_empty());
    agent.finish().await;
}
