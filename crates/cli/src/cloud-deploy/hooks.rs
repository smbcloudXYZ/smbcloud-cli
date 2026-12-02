//! Hooks a deploy target declares in `.smb/config.toml`: `pre_build` and
//! `verify_urls`. `pre_launch` runs on the server, so the Rust strategy runs it.

use {
    crate::{
        cli::CommandResult,
        ui::{fail_message, succeed_symbol},
    },
    anyhow::{anyhow, Result},
    smbcloud_model::project::Project,
    spinners::{Spinner, Spinners},
    std::{
        process::{Command, Stdio},
        time::Duration,
    },
};

const VERIFY_ATTEMPTS: u32 = 30;
const VERIFY_DELAY: Duration = Duration::from_secs(1);
const VERIFY_TIMEOUT: Duration = Duration::from_secs(10);

/// Rejects a hook that cannot run as written, before anything is built or
/// shipped. A `pre_launch` that were silently skipped could be a missing backup.
pub(crate) fn validate(project: &Project, over_https: bool) -> Result<()> {
    for (key, command) in [
        ("pre_build", project.pre_build.as_deref()),
        ("pre_launch", project.pre_launch.as_deref()),
    ] {
        if command.is_some_and(|command| command.trim().is_empty()) {
            return Err(anyhow!(fail_message(&format!(
                "{key} in .smb/config.toml is empty. Give it a command, or remove it."
            ))));
        }
    }

    if project.pre_launch.is_some() && (over_https || project.kind.as_deref() != Some("rust")) {
        return Err(anyhow!(fail_message(
            "pre_launch in .smb/config.toml only runs for kind = \"rust\" apps deployed over \
             SSH. This app is not one, so nothing was run."
        )));
    }

    if let Some(url) = project
        .verify_urls
        .iter()
        .flatten()
        .find(|url| !url.starts_with("https://") && !url.starts_with("http://"))
    {
        return Err(anyhow!(fail_message(&format!(
            "verify_urls in .smb/config.toml: '{url}' must start with https:// or http://."
        ))));
    }

    Ok(())
}

/// Runs `command` in the current directory, the one holding `.smb/`.
pub(crate) fn run_pre_build(command: &str) -> Result<()> {
    println!(
        "  {} {}    {}",
        console::style("\u{25fc}").cyan(),
        console::style("Pre-build").white().bold(),
        console::style(command).dim(),
    );

    let status = shell(command)
        .stdin(Stdio::null())
        .status()
        .map_err(|error| anyhow!(fail_message(&format!("Failed to run pre_build: {error}"))))?;

    if !status.success() {
        return Err(anyhow!(fail_message(&format!(
            "pre_build exited with {status}. Nothing was deployed."
        ))));
    }

    Ok(())
}

#[cfg(not(windows))]
fn shell(command: &str) -> Command {
    let mut shell = Command::new("sh");
    shell.args(["-c", command]);
    shell
}

#[cfg(windows)]
fn shell(command: &str) -> Command {
    use std::os::windows::process::CommandExt;

    let mut shell = Command::new("cmd");
    // `args` would quote the line in a way cmd does not parse.
    shell.arg("/C").raw_arg(command);
    shell
}

/// Turns a finished deploy into a failed command when one of `urls` does not
/// answer with a success status.
pub(crate) async fn verify_deploy(
    deployed: CommandResult,
    urls: Vec<String>,
) -> Result<CommandResult> {
    if urls.is_empty() {
        return Ok(deployed);
    }

    // Persist first: the deploy's spinner would otherwise draw over these lines.
    deployed.stop_and_persist();
    check_urls(&urls, VERIFY_ATTEMPTS, VERIFY_DELAY).await?;

    Ok(CommandResult {
        spinner: Spinner::new(Spinners::Hamburger, String::new()),
        symbol: succeed_symbol(),
        msg: format!("Verified {} URL(s)", urls.len()),
    })
}

async fn check_urls(urls: &[String], attempts: u32, delay: Duration) -> Result<()> {
    let http = reqwest::Client::builder()
        .timeout(VERIFY_TIMEOUT)
        .build()
        .map_err(|error| anyhow!("Failed to create the HTTP client: {error}"))?;

    for url in urls {
        let mut attempt = 1;
        loop {
            let problem = match http.get(url).send().await {
                Ok(response) if response.status().is_success() => break,
                Ok(response) => format!("HTTP {}", response.status()),
                Err(error) => error.to_string(),
            };
            if attempt >= attempts {
                return Err(anyhow!(fail_message(&format!(
                    "Deployed, but {url} failed verification after {attempts} attempts: {problem}"
                ))));
            }
            attempt += 1;
            tokio::time::sleep(delay).await;
        }
        println!(
            "  {} {}    {}",
            console::style("\u{25fc}").cyan(),
            console::style("Verify").white().bold(),
            console::style(url).dim(),
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use {
        super::*,
        tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        },
    };

    fn project(fields: serde_json::Value) -> Project {
        let mut value = serde_json::json!({ "id": 1, "path": null });
        if let (Some(value), Some(fields)) = (value.as_object_mut(), fields.as_object()) {
            value.extend(fields.clone());
        }
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_target_without_hooks_is_valid() {
        assert!(validate(&project(serde_json::json!({})), true).is_ok());
    }

    #[test]
    fn pre_launch_needs_a_rust_app_over_ssh() {
        let rust = project(serde_json::json!({ "kind": "rust", "pre_launch": "true" }));
        assert!(validate(&rust, false).is_ok());
        assert!(validate(&rust, true).is_err());
        let other = project(serde_json::json!({ "kind": "vite-spa", "pre_launch": "true" }));
        assert!(validate(&other, false).is_err());
    }

    #[test]
    fn empty_commands_and_bare_hosts_are_refused() {
        for fields in [
            serde_json::json!({ "pre_build": " " }),
            serde_json::json!({ "kind": "rust", "pre_launch": "" }),
            serde_json::json!({ "verify_urls": ["example.com/healthz"] }),
        ] {
            assert!(validate(&project(fields), false).is_err());
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn a_failing_pre_build_is_an_error() {
        assert!(run_pre_build("true").is_ok());
        assert!(run_pre_build("false").is_err());
        assert!(run_pre_build("cd /nonexistent-directory && true").is_err());
    }

    /// Answers each connection with the next status in `statuses`.
    async fn server(statuses: Vec<u16>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/healthz", listener.local_addr().unwrap());
        tokio::spawn(async move {
            for status in statuses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = [0; 1024];
                let _read = stream.read(&mut request).await.unwrap();
                let reply = format!(
                    "HTTP/1.1 {status} x\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                );
                stream.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        url
    }

    #[tokio::test]
    async fn verification_waits_for_a_success_status() {
        let url = server(vec![503, 200]).await;
        assert!(check_urls(&[url], 3, Duration::from_millis(1))
            .await
            .is_ok());
    }

    #[tokio::test]
    async fn verification_gives_up() {
        let url = server(vec![503, 503]).await;
        let error = check_urls(&[url], 2, Duration::from_millis(1))
            .await
            .unwrap_err();
        assert!(error.to_string().contains("503"), "{error}");
    }
}
