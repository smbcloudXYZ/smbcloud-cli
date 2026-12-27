//! `smb env`: the app's environment variables on smbCloud, by name. A value is
//! read from a prompt, standard input or a file. It is never taken from the
//! command line and never printed, in results or in errors.

use {
    super::{
        env_file::{process_env_export, RESERVED},
        process_deploy_artifact::env_token,
    },
    crate::{
        ci::is_ci,
        cli::{CommandResult, EnvCommands, EnvTarget},
        client,
        flags::done,
        token::get_smb_token::get_smb_token,
        ui::{
            fail_message,
            prompt::{confirm, password},
        },
    },
    anyhow::{anyhow, Result},
    smbcloud_model::error_codes::ErrorResponse,
    smbcloud_network::environment::Environment,
    smbcloud_networking_project::crud_app_env_vars::{
        delete_env_var, list_env_vars, set_env_vars, EnvVarName,
    },
    smbcloud_utils::config::Config,
    std::{
        collections::BTreeMap,
        io::{IsTerminal, Read},
        path::Path,
    },
};

const DEPLOY_TO_APPLY: &str = "Deploy the app to apply the change.";

pub async fn process_env(env: Environment, command: EnvCommands) -> Result<CommandResult> {
    match command {
        EnvCommands::Export { app, output } => process_env_export(env, &app, &output).await,
        EnvCommands::List { target } => {
            let app_id = target_app_id(target)?;
            let names = list_env_vars(env, client(), &token(env)?, &app_id)
                .await
                .map_err(api_error)?;
            if names.is_empty() {
                return Ok(done("No variables yet."));
            }
            print_names(&names);
            Ok(done(&count(names.len())))
        }
        EnvCommands::Set { key, stdin, target } => {
            check_name(&key)?;
            let app_id = target_app_id(target)?;
            let token = token(env)?;
            let value = read_value(&key, stdin)?;
            let vars = BTreeMap::from([(key.clone(), value)]);
            set_env_vars(env, client(), &token, &app_id, &vars)
                .await
                .map_err(api_error)?;
            Ok(done(&format!("Set {key}. {DEPLOY_TO_APPLY}")))
        }
        EnvCommands::Import { file, yes, target } => {
            let from_stdin = file.as_os_str() == "-";
            if !yes && (from_stdin || cannot_ask()) {
                return Err(failure(
                    "Pass --yes to import without a question. Reading from standard input or \
                     running without a terminal leaves no way to ask.",
                ));
            }
            let app_id = target_app_id(target)?;
            let token = token(env)?;
            let import = if from_stdin {
                Import::from_text(&read_stdin()?)?
            } else {
                Import::from_file(&file)?
            };
            let existing = list_env_vars(env, client(), &token, &app_id)
                .await
                .map_err(api_error)?;
            print_import(&import, &existing);
            if !yes && !confirm(&format!("Set {}?", count(import.vars.len())), false)? {
                return Ok(done("Nothing changed."));
            }
            set_env_vars(env, client(), &token, &app_id, &import.vars)
                .await
                .map_err(api_error)?;
            Ok(done(&format!(
                "Set {}. {DEPLOY_TO_APPLY}",
                count(import.vars.len())
            )))
        }
        EnvCommands::Unset { key, yes, target } => {
            check_name(&key)?;
            if !yes && cannot_ask() {
                return Err(failure(
                    "Pass --yes to remove a variable without a question.",
                ));
            }
            let app_id = target_app_id(target)?;
            let token = token(env)?;
            if !yes && !confirm(&format!("Remove {key}?"), false)? {
                return Ok(done("Nothing changed."));
            }
            delete_env_var(env, client(), &token, &app_id, &key)
                .await
                .map_err(api_error)?;
            Ok(done(&format!("Removed {key}. {DEPLOY_TO_APPLY}")))
        }
    }
}

/// The variables of an env file, ready to send.
pub(crate) struct Import {
    pub(crate) vars: BTreeMap<String, String>,
    /// Names the deploy sets itself, which the API refuses.
    pub(crate) ignored: Vec<String>,
}

impl Import {
    pub(crate) fn from_file(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| failure(&format!("Could not read {}: {error}", path.display())))?;
        Self::from_text(&text)
    }

    fn from_text(text: &str) -> Result<Self> {
        let mut vars = parse_dotenv(text)?;
        for key in vars.keys() {
            check_name(key)?;
        }
        let ignored: Vec<String> = RESERVED
            .iter()
            .filter(|key| vars.remove(**key).is_some())
            .map(|key| (*key).to_owned())
            .collect();
        if vars.is_empty() {
            return Err(failure("There are no variables to import."));
        }
        Ok(Self { vars, ignored })
    }
}

fn failure(message: &str) -> anyhow::Error {
    anyhow!(fail_message(message))
}

fn api_error(error: ErrorResponse) -> anyhow::Error {
    let ErrorResponse::Error { message, .. } = error;
    failure(&message)
}

fn token(env: Environment) -> Result<String> {
    match env_token() {
        Some(token) => Ok(token),
        None => get_smb_token(env),
    }
}

fn cannot_ask() -> bool {
    is_ci() || !std::io::stdin().is_terminal()
}

fn count(number: usize) -> String {
    format!("{number} variable{}", if number == 1 { "" } else { "s" })
}

/// The API has the same rule. Checking here means `KEY=value` is refused before
/// anything is sent, and the message leaves the value out.
pub(crate) fn check_name(key: &str) -> Result<()> {
    if key.contains('=') {
        return Err(failure(
            "Pass only the name, not KEY=value: a value on the command line stays in the shell \
             history. The value is asked for, or read with --stdin.",
        ));
    }
    let valid = key
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && key.chars().next().is_some_and(|c| !c.is_ascii_digit());
    if !valid {
        return Err(failure(&format!(
            "Environment variable name '{key}' must match [A-Z_][A-Z0-9_]*."
        )));
    }
    Ok(())
}

fn target_app_id(target: EnvTarget) -> Result<String> {
    match target.app {
        Some(app) => Ok(app),
        None => app_id_from_config(Path::new(".smb/config.toml"), target.project.as_deref()),
    }
}

/// Reads the app id from the config without the setup prompts `smb deploy` has.
fn app_id_from_config(path: &Path, project: Option<&str>) -> Result<String> {
    let text = std::fs::read_to_string(path).map_err(|_| {
        failure("No .smb/config.toml here. Pass --app <id>, or run this in a project folder.")
    })?;
    let config: Config = toml::from_str(&text).map_err(|error| {
        failure(&format!(
            "Could not read {}: {}",
            path.display(),
            error.message()
        ))
    })?;
    if let Some(message) = config.app_id_conflict() {
        return Err(failure(&message));
    }
    let projects = config.projects.unwrap_or_default();
    let selected = match project {
        Some(name) => projects.iter().find(|entry| entry.name == name),
        None => Some(&config.project),
    };
    selected
        .and_then(|entry| entry.deploy_app_id())
        .ok_or_else(|| {
            let with_apps: Vec<&str> = projects
                .iter()
                .filter(|entry| entry.deploy_app_id().is_some())
                .map(|entry| entry.name.as_str())
                .collect();
            if with_apps.is_empty() {
                failure("There is no app id in .smb/config.toml. Pass --app <id>.")
            } else {
                failure(&format!(
                    "Pass --project <name> to choose an app. Available: {}.",
                    with_apps.join(", ")
                ))
            }
        })
}

fn read_value(key: &str, stdin: bool) -> Result<String> {
    if stdin {
        let mut value = read_stdin()?;
        if value.ends_with('\n') {
            value.pop();
            if value.ends_with('\r') {
                value.pop();
            }
        }
        return Ok(value);
    }
    if cannot_ask() {
        return Err(failure("Pass --stdin and pipe the value in."));
    }
    password(&format!("Value of {key}"))
}

fn read_stdin() -> Result<String> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| failure(&format!("Could not read standard input: {error}")))?;
    Ok(text)
}

fn print_names(names: &[EnvVarName]) {
    let width = names.iter().map(|name| name.key.len()).max().unwrap_or(0);
    for name in names {
        println!(
            "{:width$}  {}",
            name.key,
            name.updated_at.as_deref().unwrap_or("-")
        );
    }
}

fn print_import(import: &Import, existing: &[EnvVarName]) {
    for key in import.vars.keys() {
        let replaces = existing.iter().any(|name| &name.key == key);
        println!("{key}  {}", if replaces { "replaces" } else { "new" });
    }
    for key in &import.ignored {
        println!("{key}  ignored, the deploy sets it");
    }
}

/// Parses an env file by the same rules as the console's import: an optional
/// `export`, literal single quotes, double quotes with escapes, quoted values
/// that span lines, and ` # comment` after an unquoted value. The last
/// duplicate wins. `$NAME` is kept as text.
///
/// A line it cannot read is an error that names the line number only, because
/// the line may hold a secret.
pub(crate) fn parse_dotenv(text: &str) -> Result<BTreeMap<String, String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = text.replace("\r\n", "\n");
    let mut vars = BTreeMap::new();
    let mut lines = text.split('\n').enumerate();

    while let Some((index, line)) = lines.next() {
        let number = index + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let assignment = match trimmed.strip_prefix("export") {
            Some(rest) if rest.starts_with([' ', '\t']) => rest.trim_start(),
            _ => trimmed,
        };
        let Some((key, value)) = assignment.split_once('=') else {
            return Err(failure(&format!("Line {number} is not KEY=value.")));
        };
        let key = key.trim_end();
        let starts_like_a_name = key
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
        if !starts_like_a_name || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(failure(&format!("Line {number} is not KEY=value.")));
        }

        let quoted = value.trim_start();
        let value = match quoted.chars().next() {
            Some(quote @ ('\'' | '"')) => {
                // The untrimmed line, so spaces before a line break inside the
                // quotes are kept.
                let start = line.len() - line.trim_start().len() + trimmed.len() - quoted.len() + 1;
                let mut rest = line.get(start..).unwrap_or_default().to_owned();
                let mut collected = String::new();
                loop {
                    if let Some(after) = take_quoted(&rest, quote, &mut collected) {
                        let after = after.trim();
                        if !after.is_empty() && !after.starts_with('#') {
                            return Err(failure(&format!(
                                "Line {number} has text after the closing quote."
                            )));
                        }
                        break;
                    }
                    let Some((_, next)) = lines.next() else {
                        return Err(failure(&format!(
                            "The quote opened on line {number} is never closed."
                        )));
                    };
                    collected.push('\n');
                    rest = next.to_owned();
                }
                collected
            }
            _ => without_comment(value).trim().to_owned(),
        };
        vars.insert(key.to_owned(), value);
    }
    Ok(vars)
}

/// Appends quoted text to `collected`. Returns what follows the closing quote,
/// or `None` when the quote is still open at the end of the line.
fn take_quoted<'a>(text: &'a str, quote: char, collected: &mut String) -> Option<&'a str> {
    let mut characters = text.char_indices();
    while let Some((position, character)) = characters.next() {
        if character == quote {
            return text.get(position + quote.len_utf8()..);
        }
        if quote == '"' && character == '\\' {
            match characters.next() {
                Some((_, 'n')) => collected.push('\n'),
                Some((_, 'r')) => collected.push('\r'),
                Some((_, 't')) => collected.push('\t'),
                Some((_, escaped @ ('"' | '\\'))) => collected.push(escaped),
                Some((_, other)) => {
                    collected.push('\\');
                    collected.push(other);
                }
                None => collected.push('\\'),
            }
            continue;
        }
        collected.push(character);
    }
    None
}

fn without_comment(value: &str) -> &str {
    let mut previous_is_space = false;
    for (position, character) in value.char_indices() {
        if character == '#' && previous_is_space {
            return value.get(..position).unwrap_or(value);
        }
        previous_is_space = character.is_whitespace();
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Vec<(String, String)> {
        parse_dotenv(text).unwrap().into_iter().collect()
    }

    fn pair(key: &str, value: &str) -> (String, String) {
        (key.to_owned(), value.to_owned())
    }

    #[test]
    fn reads_plain_exported_and_commented_lines() {
        let text =
            "\u{feff}# head\r\nA=one two # note\r\n\r\nexport B = x#y\nC=\nexported=1\nA2=$HOME\n";
        assert_eq!(
            parsed(text),
            vec![
                pair("A", "one two"),
                pair("A2", "$HOME"),
                pair("B", "x#y"),
                pair("C", ""),
                pair("exported", "1"),
            ]
        );
    }

    #[test]
    fn reads_quotes_escapes_and_values_that_span_lines() {
        let text = "A='a \\n $B # c' # note\nB=\"q \\\" \\\\ \\n \\d\"\nKEY=\"-----BEGIN  \n mid\n-----END\"\nZ=1\n";
        assert_eq!(
            parsed(text),
            vec![
                pair("A", "a \\n $B # c"),
                pair("B", "q \" \\ \n \\d"),
                pair("KEY", "-----BEGIN  \n mid\n-----END"),
                pair("Z", "1"),
            ]
        );
    }

    #[test]
    fn reads_quotes_on_an_indented_line_with_wide_characters() {
        assert_eq!(parsed("  A = 'é ü'  \n"), vec![pair("A", "é ü")]);
    }

    #[test]
    fn the_last_duplicate_wins() {
        assert_eq!(parsed("A=1\nA=2\n"), vec![pair("A", "2")]);
    }

    #[test]
    fn bad_lines_are_named_by_number_and_never_quoted() {
        for (text, number) in [
            ("A=1\nhunter2\n", "2"),
            ("A='hunter2\nB=2\n", "1"),
            ("A='x' hunter2\n", "1"),
            ("\nhunter2 x=1\n", "2"),
        ] {
            let message = parse_dotenv(text).unwrap_err().to_string();
            assert!(message.contains(number), "{message}");
            assert!(!message.contains("hunter2"), "{message}");
        }
    }

    #[test]
    fn a_value_on_the_command_line_is_refused_without_repeating_it() {
        let message = check_name("TOKEN=hunter2").unwrap_err().to_string();
        assert!(!message.contains("hunter2"), "{message}");
        assert!(check_name("TOKEN_2").is_ok());
        for key in ["", "2A", "lower", "A-B"] {
            assert!(check_name(key).is_err(), "{key:?}");
        }
    }

    #[test]
    fn import_leaves_out_what_the_deploy_sets() {
        let import = Import::from_text("PORT=1\nNODE_ENV=production\nA=1\n").unwrap();
        assert_eq!(import.vars.keys().collect::<Vec<_>>(), vec!["A"]);
        assert_eq!(import.ignored, vec!["NODE_ENV", "PORT"]);
        assert!(Import::from_text("PORT=1\n").is_err());
        assert!(Import::from_text("lower=1\n").is_err());
    }

    #[test]
    fn the_app_comes_from_the_config() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.toml");
        assert!(app_id_from_config(&path, None).is_err());

        let project = |name: &str, app: Option<&str>| {
            let app = app.map_or(String::new(), |id| format!("frontend_app_id = \"{id}\"\n"));
            format!(
                "id = 1\nname = \"{name}\"\nrunner = 0\ndeployment_method = 0\n{app}\
                 created_at = \"2026-01-01T00:00:00Z\"\nupdated_at = \"2026-01-01T00:00:00Z\"\n"
            )
        };
        std::fs::write(
            &path,
            format!("name = \"x\"\n[project]\n{}", project("x", Some("one"))),
        )
        .unwrap();
        assert_eq!(app_id_from_config(&path, None).unwrap(), "one");

        let renamed = project("x", Some("one")).replace("frontend_app_id", "app_id");
        std::fs::write(&path, format!("name = \"x\"\n[project]\n{renamed}")).unwrap();
        assert_eq!(app_id_from_config(&path, None).unwrap(), "one");

        std::fs::write(
            &path,
            format!(
                "name = \"x\"\n[project]\n{}[[projects]]\n{}",
                project("x", None),
                project("web", Some("two"))
            ),
        )
        .unwrap();
        assert_eq!(app_id_from_config(&path, Some("web")).unwrap(), "two");
        for project in [None, Some("other")] {
            let message = app_id_from_config(&path, project).unwrap_err().to_string();
            assert!(message.contains("web"), "{message}");
        }
    }
}
