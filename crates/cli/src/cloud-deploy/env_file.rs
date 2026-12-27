//! Delivers an app's environment variables to its server as a private env file.
//! systemd reads it through `EnvironmentFile=` and a PM2 app through Node's
//! `--env-file`.

use {
    super::{process_deploy::deploy_config_error_message, process_deploy_artifact::env_token},
    crate::{
        cli::CommandResult,
        client,
        token::get_smb_token::get_smb_token,
        ui::{fail_message, succeed_message, succeed_symbol},
    },
    anyhow::{anyhow, Result},
    base64::{engine::general_purpose::STANDARD as BASE64, Engine},
    smbcloud_network::environment::Environment,
    smbcloud_networking_project::crud_app_deploy_config::get_app_deploy_config,
    spinners::{Spinner, Spinners},
    std::{
        collections::{BTreeMap, HashMap},
        io::Write,
        path::Path,
    },
};

/// Set by the deploy and the service definition, so a stored value must not
/// override them.
pub(super) const RESERVED: [&str; 3] = ["NODE_ENV", "PORT", "HOSTNAME"];

/// Renders `KEY='value'` lines, which a POSIX shell and systemd's
/// `EnvironmentFile=` both read literally. Neither has a way to carry a single
/// quote inside that form that the other reads the same way, so such values are
/// refused. Errors name the key and never the value.
fn render(env: &HashMap<String, serde_json::Value>) -> Result<String> {
    render_with(env, "a single quote or a line break", |value| {
        (!value.contains(['\'', '\n', '\r', '\0'])).then(|| format!("'{value}'"))
    })
}

/// Renders lines for Node's `--env-file`. It reads single quotes and backticks
/// literally, line breaks included, and expands only `\n` in double quotes, so
/// most values fit one of the three.
fn render_for_node(env: &HashMap<String, serde_json::Value>) -> Result<String> {
    render_with(
        env,
        "a carriage return, or a mix of quotes that no env file line can hold",
        |value| {
            if value.contains(['\r', '\0']) {
                return None;
            }
            let quote = ['\'', '`', '"'].into_iter().find(|quote| {
                !value.contains(*quote) && (*quote != '"' || !value.contains("\\n"))
            })?;
            Some(format!("{quote}{value}{quote}"))
        },
    )
}

fn render_with(
    env: &HashMap<String, serde_json::Value>,
    refused: &str,
    quote: impl Fn(&str) -> Option<String>,
) -> Result<String> {
    let sorted: BTreeMap<&String, &serde_json::Value> = env.iter().collect();
    let mut content = String::new();
    for (key, value) in sorted {
        if RESERVED.contains(&key.as_str()) {
            continue;
        }
        let valid_key = key
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            && key.chars().next().is_some_and(|c| !c.is_ascii_digit());
        if !valid_key {
            return Err(anyhow!(fail_message(&format!(
                "Environment variable name '{key}' must match [A-Z_][A-Z0-9_]*."
            ))));
        }
        let value = match value {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Null => String::new(),
            other => other.to_string(),
        };
        let quoted = quote(&value).ok_or_else(|| {
            anyhow!(fail_message(&format!(
                "The value of {key} contains {refused}. Change it in the console and deploy again."
            )))
        })?;
        content.push_str(&format!("{key}={quoted}\n"));
    }
    Ok(content)
}

/// `smb env export`: writes an app's console variables to `output` as an env
/// file (mode 600), for a deploy that does not go through `smb deploy`. Uses
/// `SMB_TOKEN` when set, so CI can run it with the app's deploy token. Values
/// go only to the file, never to the terminal.
pub async fn process_env_export(
    env: Environment,
    app_id: &str,
    output: &Path,
) -> Result<CommandResult> {
    let token = match env_token() {
        Some(token) => token,
        None => get_smb_token(env)?,
    };
    let config = get_app_deploy_config(env, client(), &token, app_id)
        .await
        .map_err(|error| anyhow!(fail_message(&deploy_config_error_message(&error, app_id))))?;
    let content = render(&config.pm2_env.unwrap_or_default())?;
    write_private(output, &content)?;
    let count = content.lines().count();
    Ok(CommandResult {
        spinner: Spinner::new(Spinners::Hamburger, String::new()),
        symbol: succeed_symbol(),
        msg: succeed_message(&format!(
            "Wrote {count} variable{} to {}.",
            if count == 1 { "" } else { "s" },
            output.display()
        )),
    })
}

/// Writes through a temporary file in the same directory, which the tempfile
/// crate creates with mode 600, so the values never sit in a readable file.
fn write_private(output: &Path, content: &str) -> Result<()> {
    let directory = match output.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(|error| {
        anyhow!(
            "Could not create a file in {}: {error}",
            directory.display()
        )
    })?;
    file.write_all(content.as_bytes())?;
    file.persist(output)
        .map_err(|error| anyhow!("Could not write {}: {}", output.display(), error.error))?;
    Ok(())
}

/// Shell that writes `$HOME/.smbcloud/env/<app>.env` on the server.
///
/// Defines `SMB_ENV_FILE`, `SMB_ENV_WRITTEN` and `restore_env`, so it has to
/// run in the same script as whatever restarts the service. `None` means the
/// server sent no env map, and the file on the host is left as it is. An empty
/// map is authoritative: it empties a file an earlier deploy wrote, and creates
/// nothing otherwise. The content travels base64 encoded, so no value is ever
/// interpolated into shell source.
pub(super) fn write_snippet(
    app: &str,
    env: Option<&HashMap<String, serde_json::Value>>,
) -> Result<String> {
    write_content(app, env.map(render).transpose()?)
}

/// `write_snippet` for an app started with Node's `--env-file`.
pub(super) fn write_node_snippet(
    app: &str,
    env: Option<&HashMap<String, serde_json::Value>>,
) -> Result<String> {
    write_content(app, env.map(render_for_node).transpose()?)
}

fn write_content(app: &str, content: Option<String>) -> Result<String> {
    let valid_app = !app.is_empty()
        && app
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if !valid_app {
        return Err(anyhow!(fail_message(&format!(
            "'{app}' cannot name an env file: use letters, digits, '-', '_' and '.'."
        ))));
    }

    let mut script = format!(
        r#"SMB_ENV_FILE="$HOME/.smbcloud/env/{app}.env"
SMB_ENV_WRITTEN=
restore_env() {{
    if [ -n "$SMB_ENV_WRITTEN" ]; then
        cp -p "$SMB_ENV_FILE.previous" "$SMB_ENV_FILE"
    fi
}}

"#
    );
    let Some(content) = content else {
        return Ok(script);
    };
    let guard = if content.is_empty() {
        r#"[ -f "$SMB_ENV_FILE" ]"#
    } else {
        "true"
    };
    script.push_str(&format!(
        r#"if {guard}; then
    (
        umask 077
        mkdir -p "$HOME/.smbcloud/env"
        if [ -f "$SMB_ENV_FILE" ]; then
            cp -p "$SMB_ENV_FILE" "$SMB_ENV_FILE.previous"
        else
            : > "$SMB_ENV_FILE.previous"
        fi
        printf '%s' '{blob}' | base64 -d > "$SMB_ENV_FILE.new"
        mv -f "$SMB_ENV_FILE.new" "$SMB_ENV_FILE"
    )
    SMB_ENV_WRITTEN=1
fi

"#,
        blob = BASE64.encode(content),
    ));
    Ok(script)
}

/// Shell that points a `systemctl --user` unit at the env file through a
/// drop-in. Drop-ins load after the unit's own `EnvironmentFile=`, so console
/// values win over a hand-kept `.env`. Needs `UNIT` and `SMB_ENV_FILE`.
pub(super) fn systemd_drop_in_snippet(app: &str) -> String {
    format!(
        r#"if [ -f "$SMB_ENV_FILE" ]; then
    mkdir -p "$HOME/.config/systemd/user/$UNIT.d"
    printf '[Service]\nEnvironmentFile=-%%h/.smbcloud/env/{app}.env\n' \
        > "$HOME/.config/systemd/user/$UNIT.d/smbcloud-env.conf"
    systemctl --user daemon-reload
fi

"#
    )
}

#[cfg(test)]
mod tests {
    use {super::*, serde_json::json};

    fn map(pairs: &[(&str, serde_json::Value)]) -> HashMap<String, serde_json::Value> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    #[test]
    fn renders_sorted_literal_lines_without_reserved_names() {
        let env = map(&[
            ("B", json!("two words $HOME `id` \\n \"q\"")),
            ("A", json!(3)),
            ("PORT", json!("1")),
        ]);
        assert_eq!(
            render(&env).unwrap(),
            "A='3'\nB='two words $HOME `id` \\n \"q\"'\n"
        );
    }

    #[test]
    fn refuses_unrepresentable_values_without_printing_them() {
        for value in ["hunter2'", "hunter2\nmore", "hunter2\r"] {
            let message = render(&map(&[("SECRET", json!(value))]))
                .unwrap_err()
                .to_string();
            assert!(message.contains("SECRET"), "{message}");
            assert!(!message.contains("hunter2"), "{message}");
        }
    }

    #[test]
    fn refuses_names_that_are_not_variables() {
        for key in ["1A", "a", "A B", "A;id", ""] {
            assert!(render(&map(&[(key, json!("x"))])).is_err(), "{key:?}");
        }
        assert!(write_snippet("../x", None).is_err());
    }

    #[test]
    fn never_puts_a_value_in_the_script() {
        let script = write_snippet("api", Some(&map(&[("SECRET", json!("hunter2"))]))).unwrap();
        assert!(!script.contains("hunter2"));
        assert!(!script.contains("SECRET="));
    }

    #[test]
    fn node_reads_back_every_value_it_is_given() {
        let values = [
            ("PLAIN", "two words # not a comment"),
            ("PADDED", "  x  "),
            ("EMPTY", ""),
            ("DOLLARS", "$HOME ${HOME} $(id) \\n \\"),
            ("SINGLE", "it's"),
            ("PEM", "-----BEGIN-----\nabc=\n-----END-----\n"),
            ("ALL_BUT_DOUBLE", "it's `x`"),
            ("JSON", r#"{"a":"b"}"#),
        ];
        let env: HashMap<String, serde_json::Value> = values
            .iter()
            .map(|(key, value)| ((*key).to_owned(), json!(value)))
            .collect();
        let content = render_for_node(&env).unwrap();
        for value in ["a\r", "' ` \"", "' ` \\n"] {
            let message = render_for_node(&map(&[("SECRET", json!(value))]))
                .unwrap_err()
                .to_string();
            assert!(message.contains("SECRET"), "{message}");
            assert!(!message.contains('`'), "{message}");
        }

        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("app.env");
        std::fs::write(&file, content).unwrap();
        let Ok(output) = std::process::Command::new("node")
            .arg(format!("--env-file={}", file.display()))
            .args(["-p", "JSON.stringify(process.env)"])
            .output()
        else {
            return;
        };
        let seen: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        for (key, value) in values {
            assert_eq!(seen[key], value, "{key}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn export_file_is_private_and_replaces_an_old_one() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("app.env");
        std::fs::write(&output, "OLD='1'\n").unwrap();
        write_private(&output, "A='1'\n").unwrap();
        assert_eq!(std::fs::read_to_string(&output).unwrap(), "A='1'\n");
        let mode = std::fs::metadata(&output).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[cfg(unix)]
    mod on_a_host {
        use {super::*, std::path::Path, std::process::Command};

        fn run(home: &Path, script: &str) {
            let status = Command::new("sh")
                .arg("-c")
                .arg(format!("set -e\n{script}"))
                .env("HOME", home)
                .status()
                .unwrap();
            assert!(status.success());
        }

        #[test]
        fn writes_a_private_file_that_a_shell_reads_back() {
            use std::os::unix::fs::PermissionsExt;
            let home = tempfile::tempdir().unwrap();
            let env = map(&[("A", json!("two words $HOME"))]);
            let script = write_snippet("api", Some(&env)).unwrap();
            run(
                home.path(),
                &format!("{script}. \"$SMB_ENV_FILE\"\n[ \"$A\" = 'two words $HOME' ]\n"),
            );
            let file = home.path().join(".smbcloud/env/api.env");
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        #[test]
        fn restore_brings_back_the_previous_values() {
            let home = tempfile::tempdir().unwrap();
            let first = write_snippet("api", Some(&map(&[("A", json!("1"))]))).unwrap();
            run(home.path(), &first);
            let second = write_snippet("api", Some(&map(&[("A", json!("2"))]))).unwrap();
            run(home.path(), &format!("{second}restore_env\n"));
            let file = home.path().join(".smbcloud/env/api.env");
            assert_eq!(std::fs::read_to_string(file).unwrap(), "A='1'\n");
        }

        #[test]
        fn only_an_empty_map_clears_an_existing_file() {
            let home = tempfile::tempdir().unwrap();
            let file = home.path().join(".smbcloud/env/api.env");
            let empty = write_snippet("api", Some(&HashMap::new())).unwrap();
            run(home.path(), &empty);
            assert!(!file.exists());

            let set = write_snippet("api", Some(&map(&[("A", json!("1"))]))).unwrap();
            run(home.path(), &set);
            run(home.path(), &write_snippet("api", None).unwrap());
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "A='1'\n");
            run(home.path(), &empty);
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
        }
    }
}
