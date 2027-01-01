use crate::{
    cli::CommandResult,
    client,
    cloud_auth::{
        auth_app::{
            create_auth_app, delete_auth_app, get_auth_app, get_auth_apps, get_auth_clients,
            update_auth_app, update_auth_app_branding, update_auth_client_branding,
        },
        cli::{BrandingCommands, BrandingField, ClientsCommands, Commands, SendingCommands},
        render::{
            print_auth_app_detail, print_auth_apps, print_auth_clients, print_branding,
            print_client_branding, print_saved_client_branding, print_sending_status,
        },
        sending::{
            change_sending, login_from_environment_or_prompt, publish_to_namecheap, sending_status,
            SendingAction,
        },
    },
    mail::current_project::{resolve_optional_project_id, resolve_required_project_id},
    token::get_smb_token::get_smb_token,
    ui::{fail_message, fail_symbol, prompt::confirm_delete, succeed_message, succeed_symbol},
};
use anyhow::{anyhow, Result};
use smbcloud_model::app_auth::{AuthAppCreate, AuthAppUpdate, BrandingUpdate};
use smbcloud_network::environment::Environment;
use spinners::Spinner;

pub async fn process_cloud_auth(env: Environment, commands: Commands) -> Result<CommandResult> {
    match commands {
        Commands::List { project_id } => process_auth_app_list(env, project_id).await,
        Commands::Show { id, show_secret } => process_auth_app_show(env, id, show_secret).await,
        Commands::New {
            name,
            project_id,
            support_email,
        } => process_auth_app_new(env, name, project_id, support_email).await,
        Commands::Update {
            id,
            name,
            support_email,
        } => process_auth_app_update(env, id, name, support_email).await,
        Commands::Delete { id } => process_auth_app_delete(env, id).await,
        Commands::Branding { command } => process_branding(env, command).await,
        Commands::Clients { command } => process_clients(env, command).await,
        Commands::Sending { command } => process_sending(env, command).await,
    }
}

async fn process_auth_app_list(
    env: Environment,
    project_id: Option<String>,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let resolved_project_id = resolve_optional_project_id(env, normalize_optional(project_id))?;
    let mut spinner = loading_spinner("Loading Auth apps");

    let auth_apps = get_auth_apps(env, client(), access_token, resolved_project_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    print_auth_apps(&auth_apps);

    Ok(done_result(if auth_apps.is_empty() {
        "No Auth apps found."
    } else {
        "Done."
    }))
}

async fn process_auth_app_show(
    env: Environment,
    id: String,
    show_secret: bool,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let auth_app_id = normalize_required("Auth app id", id)?;
    let mut spinner = loading_spinner("Loading Auth app");

    let auth_app = get_auth_app(env, client(), access_token, auth_app_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    print_auth_app_detail(&auth_app, show_secret);

    Ok(done_result("Done."))
}

async fn process_auth_app_new(
    env: Environment,
    name: String,
    project_id: Option<String>,
    support_email: Option<String>,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let auth_app = AuthAppCreate {
        name: normalize_required("name", name)?,
        project_id: resolve_required_project_id(env, normalize_optional(project_id))?,
        support_email: normalize_optional(support_email),
    };
    let mut spinner = loading_spinner("Creating Auth app");

    let auth_app = create_auth_app(env, client(), access_token, auth_app)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Created."));
    print_auth_app_detail(&auth_app, false);

    Ok(done_result("Auth app created."))
}

async fn process_auth_app_update(
    env: Environment,
    id: String,
    name: Option<String>,
    support_email: Option<String>,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let auth_app_id = normalize_required("Auth app id", id)?;
    let update = AuthAppUpdate {
        name: normalize_optional(name),
        support_email: normalize_optional(support_email),
    };

    if update.is_empty() {
        return Err(anyhow!(
            "Specify at least one of `--name` or `--support-email`."
        ));
    }

    let mut spinner = loading_spinner("Updating Auth app");
    let auth_app = update_auth_app(env, client(), access_token, auth_app_id, update)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Updated."));
    print_auth_app_detail(&auth_app, false);

    Ok(done_result("Auth app updated."))
}

async fn process_auth_app_delete(env: Environment, id: String) -> Result<CommandResult> {
    let auth_app_id = normalize_required("Auth app id", id)?;
    let confirmed = confirm_delete(
        "Auth app deletion confirmation",
        &format!("Delete Auth app #{auth_app_id}"),
    )?;

    if !confirmed {
        return Ok(done_result("Cancelled."));
    }

    let access_token = get_smb_token(env)?;
    let spinner = loading_spinner("Deleting Auth app");

    match delete_auth_app(env, client(), access_token, auth_app_id).await {
        Ok(()) => Ok(CommandResult {
            spinner,
            symbol: succeed_symbol(),
            msg: succeed_message("Done. Auth app has been deleted."),
        }),
        Err(error) => Ok(CommandResult {
            spinner,
            symbol: fail_symbol(),
            msg: fail_message(&error.to_string()),
        }),
    }
}

async fn process_branding(env: Environment, command: BrandingCommands) -> Result<CommandResult> {
    match command {
        BrandingCommands::Show { id } => {
            let id = normalize_required("Auth app id", id)?;
            let access_token = get_smb_token(env)?;
            let auth_app = get_auth_app(env, client(), access_token.clone(), id.clone())
                .await
                .map_err(api_error)?;
            let clients = get_auth_clients(env, client(), access_token, id)
                .await
                .map_err(api_error)?;
            print_branding(&auth_app);
            print_client_branding(&clients);
        }
        BrandingCommands::Set {
            id,
            client_id,
            name,
            logo_url,
            accent_color,
            clear,
        } => {
            let id = normalize_required("Auth app id", id)?;
            let client_id = client_id
                .map(|value| normalize_required("OAuth client id", value))
                .transpose()?;
            let update = branding_update(name, logo_url, accent_color, &clear)?;
            let access_token = get_smb_token(env)?;
            match client_id {
                Some(client_id) => {
                    let updated = update_auth_client_branding(
                        env,
                        client(),
                        access_token,
                        id,
                        &client_id,
                        update,
                    )
                    .await
                    .map_err(api_error)?;
                    print_saved_client_branding(&updated);
                }
                None => {
                    let auth_app =
                        update_auth_app_branding(env, client(), access_token, id, update)
                            .await
                            .map_err(api_error)?;
                    print_branding(&auth_app);
                }
            }
        }
    }

    Ok(done_result("Done."))
}

async fn process_clients(env: Environment, command: ClientsCommands) -> Result<CommandResult> {
    let ClientsCommands::List { id } = command;
    let id = normalize_required("Auth app id", id)?;
    let access_token = get_smb_token(env)?;
    let clients = get_auth_clients(env, client(), access_token, id)
        .await
        .map_err(api_error)?;

    print_auth_clients(&clients);
    Ok(done_result("Done."))
}

fn branding_update(
    name: Option<String>,
    logo_url: Option<String>,
    accent_color: Option<String>,
    clear: &[BrandingField],
) -> Result<BrandingUpdate> {
    let mut update = BrandingUpdate {
        brand_display_name: normalize_optional(name),
        brand_logo_url: normalize_optional(logo_url),
        brand_accent_color: normalize_optional(accent_color),
    };
    for field in clear {
        let (value, flag) = match field {
            BrandingField::Name => (&mut update.brand_display_name, "--name"),
            BrandingField::LogoUrl => (&mut update.brand_logo_url, "--logo-url"),
            BrandingField::AccentColor => (&mut update.brand_accent_color, "--accent-color"),
        };
        if value.as_deref().is_some_and(|current| !current.is_empty()) {
            return Err(anyhow!("`{flag}` can't be both set and cleared."));
        }
        *value = Some(String::new());
    }

    if update.is_empty() {
        return Err(anyhow!(
            "Specify at least one of `--name`, `--logo-url`, `--accent-color` or `--clear`."
        ));
    }
    update.validate().map_err(|message| anyhow!(message))?;
    Ok(update)
}

async fn process_sending(env: Environment, command: SendingCommands) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let status = match command {
        SendingCommands::Status { id } => {
            let id = normalize_required("Auth app id", id)?;
            sending_status(env, &access_token, &id).await?
        }
        SendingCommands::Setup { id } => {
            let id = normalize_required("Auth app id", id)?;
            change_sending(env, &access_token, &id, SendingAction::Setup).await?
        }
        SendingCommands::Publish { id, namecheap: _ } => {
            let id = normalize_required("Auth app id", id)?;
            let login = login_from_environment_or_prompt()?;
            publish_to_namecheap(env, &access_token, &id, login.as_ref()).await?
        }
        SendingCommands::Enable { id } => {
            let id = normalize_required("Auth app id", id)?;
            change_sending(env, &access_token, &id, SendingAction::Enable).await?
        }
        SendingCommands::Disable { id } => {
            let id = normalize_required("Auth app id", id)?;
            let confirmed = confirm_delete(
                "Stop sending confirmation",
                &format!("Stop Auth app #{id} sending mail from its domain"),
            )?;
            if !confirmed {
                return Ok(done_result("Cancelled."));
            }
            change_sending(env, &access_token, &id, SendingAction::Disable).await?
        }
    };

    print_sending_status(&status);
    Ok(done_result("Done."))
}

fn loading_spinner(message: &str) -> Spinner {
    Spinner::new(
        spinners::Spinners::SimpleDotsScrolling,
        succeed_message(message),
    )
}

fn done_result(message: &str) -> CommandResult {
    CommandResult {
        spinner: loading_spinner("Done"),
        symbol: succeed_symbol(),
        msg: succeed_message(message),
    }
}

fn normalize_required(label: &str, value: String) -> Result<String> {
    let normalized_value = value.trim().to_string();
    if normalized_value.is_empty() {
        return Err(anyhow!("{} cannot be empty.", label));
    }
    Ok(normalized_value)
}

fn normalize_optional(value: Option<String>) -> Option<String> {
    value.and_then(|value| {
        let normalized_value = value.trim().to_string();
        if normalized_value.is_empty() {
            None
        } else {
            Some(normalized_value)
        }
    })
}

fn api_error(error: impl std::fmt::Display) -> anyhow::Error {
    anyhow!(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_sends_an_empty_value() -> Result<()> {
        let update = branding_update(None, None, None, &[BrandingField::LogoUrl])?;
        assert_eq!(update.brand_logo_url.as_deref(), Some(""));
        assert_eq!(update.brand_display_name, None);
        Ok(())
    }

    #[test]
    fn refuses_nothing_to_change_and_set_plus_clear() {
        assert!(branding_update(None, None, None, &[]).is_err());
        let both = branding_update(
            Some("Example".to_owned()),
            None,
            None,
            &[BrandingField::Name],
        );
        assert!(both.is_err());
    }
}
