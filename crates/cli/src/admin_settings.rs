//! `smb admin settings`: the platform settings an admin changes at runtime. The
//! same calls back the `admin_settings_*` MCP tools. The API refuses anyone who
//! is not a platform admin.

use crate::{
    ci,
    cli::CommandResult,
    client,
    flags::{authorized, done, send},
    token::get_smb_token::get_smb_token,
};
use anyhow::{anyhow, Result};
use clap::Subcommand;
use console::style;
use dialoguer::{theme::ColorfulTheme, Confirm};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use smbcloud_network::environment::Environment;
use smbcloud_networking::smb_base_url_builder;

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "List platform settings.")]
    List {
        #[clap(short, long, help = "Only this namespace, for example `mail`.")]
        namespace: Option<String>,
    },
    #[clap(about = "Show one setting.")]
    Get { key: String },
    #[clap(about = "Change a setting.")]
    Set {
        key: String,
        #[clap(help = "JSON, for example `true`, `40` or `[\"a\",\"b\"]`. Anything else is text.")]
        value: String,
        #[clap(long, help = "Confirm a change to a setting marked as dangerous.")]
        confirm: bool,
    },
    #[clap(about = "Show the latest changes, newest first.")]
    Changes {
        #[clap(short, long, help = "Only this namespace.")]
        namespace: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Setting {
    pub key: String,
    pub namespace: String,
    pub label: String,
    pub description: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub danger: bool,
    pub default: Value,
    pub value: Value,
    pub source: String,
    pub updated_by: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingChange {
    pub key: String,
    pub old_value: Value,
    pub new_value: Value,
    pub changed_by: Option<String>,
    pub created_at: String,
}

/// `true`, `40` and `["se"]` are JSON; a bare word is the text itself.
pub fn parse_value(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_string()))
}

fn settings_url(env: Environment, key: Option<&str>, namespace: Option<&str>) -> String {
    let mut builder = smb_base_url_builder(env, client());
    builder.add_route("v1/admin/platform_settings");
    if let Some(key) = key {
        builder.add_route(key);
    }
    if let Some(namespace) = namespace {
        builder.add_param("namespace", namespace);
    }
    builder.build()
}

pub(crate) async fn list_settings(
    env: Environment,
    token: &str,
    namespace: Option<&str>,
) -> Result<Vec<Setting>> {
    let url = settings_url(env, None, namespace);
    send(authorized(Client::new().get(url), token)).await
}

pub(crate) async fn get_setting(env: Environment, token: &str, key: &str) -> Result<Setting> {
    list_settings(env, token, None)
        .await?
        .into_iter()
        .find(|setting| setting.key == key)
        .ok_or_else(|| anyhow!("No setting is called `{key}`."))
}

/// The API asks for the key itself as `confirm` on a dangerous setting.
fn set_body(key: &str, value: &Value, confirm: bool) -> Value {
    if confirm {
        json!({ "value": value, "confirm": key })
    } else {
        json!({ "value": value })
    }
}

pub(crate) async fn set_setting(
    env: Environment,
    token: &str,
    key: &str,
    value: &Value,
    confirm: bool,
) -> Result<Setting> {
    let url = settings_url(env, Some(key), None);
    send(authorized(Client::new().patch(url), token).json(&set_body(key, value, confirm))).await
}

pub(crate) async fn list_changes(
    env: Environment,
    token: &str,
    namespace: Option<&str>,
) -> Result<Vec<SettingChange>> {
    let url = settings_url(env, Some("changes"), namespace);
    send(authorized(Client::new().get(url), token)).await
}

fn print_setting(setting: &Setting) {
    let mark = if setting.danger { " (dangerous)" } else { "" };
    println!("{} = {}{mark}", style(&setting.key).bold(), setting.value);
    println!("  {}: {}", setting.label, setting.description);
}

/// Whether to send the confirmation, asking when a person can answer.
fn confirmed(setting: &Setting, value: &Value, confirm: bool) -> Result<bool> {
    if !setting.danger || confirm {
        return Ok(confirm);
    }
    let key = &setting.key;
    if ci::is_ci() {
        return Err(anyhow!(
            "`{key}` is a dangerous setting. Pass --confirm to change it."
        ));
    }
    let yes = Confirm::with_theme(&ColorfulTheme::default())
        .with_prompt(format!("Change `{key}` from {} to {value}?", setting.value))
        .default(false)
        .interact()?;
    if yes {
        Ok(true)
    } else {
        Err(anyhow!("Nothing was changed."))
    }
}

pub async fn process_admin_settings(env: Environment, commands: Commands) -> Result<CommandResult> {
    let token = get_smb_token(env)?;
    match commands {
        Commands::List { namespace } => {
            for setting in list_settings(env, &token, namespace.as_deref()).await? {
                print_setting(&setting);
            }
            Ok(done("Done."))
        }
        Commands::Get { key } => {
            print_setting(&get_setting(env, &token, &key).await?);
            Ok(done("Done."))
        }
        Commands::Set {
            key,
            value,
            confirm,
        } => {
            let value = parse_value(&value);
            let current = get_setting(env, &token, &key).await?;
            let confirm = confirmed(&current, &value, confirm)?;
            print_setting(&set_setting(env, &token, &key, &value, confirm).await?);
            Ok(done("Setting changed."))
        }
        Commands::Changes { namespace } => {
            for change in list_changes(env, &token, namespace.as_deref()).await? {
                println!(
                    "{} {} {} -> {} ({})",
                    change.created_at,
                    style(&change.key).bold(),
                    change.old_value,
                    change.new_value,
                    change.changed_by.as_deref().unwrap_or("unknown")
                );
            }
            Ok(done("Done."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_values_are_parsed_and_bare_words_are_text() {
        assert_eq!(parse_value("true"), json!(true));
        assert_eq!(parse_value("40"), json!(40));
        assert_eq!(parse_value(r#"["se","nu"]"#), json!(["se", "nu"]));
        assert_eq!(parse_value("hello"), json!("hello"));
    }

    #[test]
    fn confirm_sends_the_key() {
        assert_eq!(
            set_body("a.b", &json!(false), true),
            json!({ "value": false, "confirm": "a.b" })
        );
        assert_eq!(set_body("a.b", &json!(1), false), json!({ "value": 1 }));
    }
}
