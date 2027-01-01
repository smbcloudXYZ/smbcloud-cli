//! `smb crm`: a team's smbCloud CRM. The same calls back the `crm_*` MCP tools.
//!
//! Approving an email and reading leads are left out on purpose: a person
//! approves on the CRM site, and an agent reads leads through the CRM's own
//! MCP address, which masks their email addresses.

use crate::{
    cli::CommandResult,
    client,
    flags::{authorized, done, error_message, send},
    token::get_smb_token::get_smb_token,
};
use anyhow::{anyhow, Result};
use clap::Subcommand;
use console::style;
use reqwest::Client;
use serde_json::{json, Value};
use smbcloud_model::crm::{Crm, CrmCreate, CrmProject, CrmSetting, CrmSync};
use smbcloud_network::environment::Environment;
use smbcloud_networking::smb_base_url_builder;

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "List the CRMs of your teams.")]
    List {},
    #[clap(about = "Show one CRM.")]
    Show { id: String },
    #[clap(about = "List your projects and whether each can have a CRM.")]
    Projects {},
    #[clap(about = "Create a CRM for a project, fed by its Auth app.")]
    Create {
        #[clap(help = "Name of the CRM.")]
        name: String,
        #[clap(short, long, help = "Project id. See `smb crm projects`.")]
        project: i64,
        #[clap(long, help = "Your team may contact its own users about its product.")]
        confirm_contact: bool,
    },
    #[clap(about = "Rename a CRM.")]
    Rename { id: String, name: String },
    #[clap(about = "Delete a CRM, with its leads, drafts and history.")]
    Delete {
        id: String,
        #[clap(long, help = "The CRM's name, to confirm.")]
        name: String,
    },
    #[clap(about = "Read and change a CRM's settings.")]
    Settings {
        #[clap(subcommand)]
        command: SettingsCommands,
    },
    #[clap(about = "Bring a CRM's leads up to date.")]
    Sync { id: String },
}

#[derive(Subcommand)]
pub enum SettingsCommands {
    #[clap(about = "List a CRM's settings.")]
    List { id: String },
    #[clap(about = "Change one setting.")]
    Set {
        id: String,
        key: String,
        #[clap(help = "New value. An empty string clears it.")]
        value: String,
        #[clap(long, help = "Confirm a change to a setting marked dangerous.")]
        confirm: bool,
    },
}

pub async fn process_crm(env: Environment, commands: Commands) -> Result<CommandResult> {
    let token = get_smb_token(env)?;
    match commands {
        Commands::List {} => {
            let crms = list_crms(env, &token).await?;
            for crm in &crms {
                print_crm(crm);
            }
            Ok(done(if crms.is_empty() {
                "No CRM yet."
            } else {
                "Done."
            }))
        }
        Commands::Show { id } => {
            print_crm(&show_crm(env, &token, &id).await?);
            Ok(done("Done."))
        }
        Commands::Projects {} => {
            for project in list_projects(env, &token).await? {
                println!(
                    "{} {} ({}): {}",
                    style(project.project_id).bold(),
                    project.project_name,
                    project.tenant_name,
                    project.blocker.as_deref().unwrap_or("ready")
                );
            }
            Ok(done("Done."))
        }
        Commands::Create {
            name,
            project,
            confirm_contact,
        } => {
            if !confirm_contact {
                return Err(anyhow!(
                    "Pass --confirm-contact to confirm that your team may contact its own users."
                ));
            }
            let input = CrmCreate {
                project_id: project,
                name,
                confirm_contact,
            };
            print_crm(&create_crm(env, &token, &input).await?);
            Ok(done("CRM created."))
        }
        Commands::Rename { id, name } => {
            print_crm(&rename_crm(env, &token, &id, &name).await?);
            Ok(done("CRM renamed."))
        }
        Commands::Delete { id, name } => {
            delete_crm(env, &token, &id, &name).await?;
            Ok(done("CRM deleted."))
        }
        Commands::Settings {
            command: SettingsCommands::List { id },
        } => {
            for setting in list_settings(env, &token, &id).await? {
                print_setting(&setting);
            }
            Ok(done("Done."))
        }
        Commands::Settings {
            command:
                SettingsCommands::Set {
                    id,
                    key,
                    value,
                    confirm,
                },
        } => {
            print_setting(&set_setting(env, &token, &id, &key, &value, confirm).await?);
            Ok(done("Setting saved."))
        }
        Commands::Sync { id } => {
            let result = sync_leads(env, &token, &id).await?;
            println!(
                "{} new, {} verified, {} closed, {} reopened",
                result.created, result.verified, result.closed, result.reopened
            );
            Ok(done("Leads are up to date."))
        }
    }
}

fn crm_url(env: Environment, segments: &[&str]) -> Result<String> {
    let mut builder = smb_base_url_builder(env, client());
    builder.add_route("v1/crm_apps");
    for segment in segments {
        // An id or key with a slash in it would reach another endpoint.
        if segment.is_empty() || segment.contains(['/', '?', '#']) || segment.starts_with('.') {
            return Err(anyhow!("`{segment}` is not a CRM id or setting name."));
        }
        builder.add_route(segment);
    }
    Ok(builder.build())
}

/// The API only takes a dangerous change that names the setting again.
fn setting_body(key: &str, value: &str, confirm: bool) -> Value {
    if confirm {
        json!({ "value": value, "confirm": key })
    } else {
        json!({ "value": value })
    }
}

pub(crate) async fn list_crms(env: Environment, token: &str) -> Result<Vec<Crm>> {
    send(authorized(Client::new().get(crm_url(env, &[])?), token)).await
}

pub(crate) async fn show_crm(env: Environment, token: &str, id: &str) -> Result<Crm> {
    send(authorized(Client::new().get(crm_url(env, &[id])?), token)).await
}

pub(crate) async fn list_projects(env: Environment, token: &str) -> Result<Vec<CrmProject>> {
    send(authorized(
        Client::new().get(crm_url(env, &["projects"])?),
        token,
    ))
    .await
}

pub(crate) async fn create_crm(env: Environment, token: &str, input: &CrmCreate) -> Result<Crm> {
    send(authorized(Client::new().post(crm_url(env, &[])?), token).json(input)).await
}

pub(crate) async fn rename_crm(env: Environment, token: &str, id: &str, name: &str) -> Result<Crm> {
    let builder =
        authorized(Client::new().patch(crm_url(env, &[id])?), token).json(&json!({ "name": name }));
    send(builder).await
}

pub(crate) async fn delete_crm(env: Environment, token: &str, id: &str, name: &str) -> Result<()> {
    let response = authorized(Client::new().delete(crm_url(env, &[id])?), token)
        .json(&json!({ "name": name }))
        .send()
        .await
        .map_err(|error| anyhow!("Couldn't reach smbCloud: {error}"))?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    Err(anyhow!(error_message(
        status.as_u16(),
        &response.text().await?
    )))
}

pub(crate) async fn list_settings(
    env: Environment,
    token: &str,
    id: &str,
) -> Result<Vec<CrmSetting>> {
    send(authorized(
        Client::new().get(crm_url(env, &[id, "settings"])?),
        token,
    ))
    .await
}

pub(crate) async fn set_setting(
    env: Environment,
    token: &str,
    id: &str,
    key: &str,
    value: &str,
    confirm: bool,
) -> Result<CrmSetting> {
    let builder = authorized(
        Client::new().patch(crm_url(env, &[id, "settings", key])?),
        token,
    )
    .json(&setting_body(key, value, confirm));
    send(builder).await
}

pub(crate) async fn sync_leads(env: Environment, token: &str, id: &str) -> Result<CrmSync> {
    send(authorized(
        Client::new().post(crm_url(env, &[id, "leads", "sync"])?),
        token,
    ))
    .await
}

fn print_crm(crm: &Crm) {
    println!("\n{} ({})", style(&crm.name).bold(), crm.id);
    let field =
        |label: &str, value: String| println!("{} {value}", style(format!("{label}:")).cyan());
    field("Project", crm.project_id.to_string());
    field("Team", crm.tenant_id.to_string());
    if let Some(host) = &crm.host {
        field("Domain", host.clone());
    }
    field(
        "Your access",
        if crm.can_manage { "manage" } else { "read" }.to_string(),
    );
    if !crm.active {
        field("Plan", "none, so it is read only".to_string());
    }
}

fn print_setting(setting: &CrmSetting) {
    let value = match &setting.value {
        Value::Null => "not set".to_string(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    println!("{}: {value}", style(&setting.key).bold());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_confirmed_change_names_the_setting_again() {
        assert_eq!(
            setting_body("sending_enabled", "true", true),
            json!({ "value": "true", "confirm": "sending_enabled" })
        );
        assert_eq!(
            setting_body("sender_name", "Ada", false),
            json!({ "value": "Ada" })
        );
    }

    #[test]
    fn an_id_cannot_reach_another_path() {
        for bad in ["", "..", "a/b", "a?x=1"] {
            assert!(
                crm_url(Environment::Dev, &[bad]).is_err(),
                "{bad:?} was accepted"
            );
        }
    }
}
