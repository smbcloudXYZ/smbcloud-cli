use {
    crate::{
        client,
        deploy::setup_project::setup_project,
        ui::{fail_message, fail_symbol, succeed_message, succeed_symbol},
    },
    anyhow::{anyhow, Result},
    git2::{Cred, CredentialType, Error},
    smbcloud_model::{
        account::User,
        app::App,
        error_codes::{ErrorCode, ErrorResponse},
        project::Project,
    },
    smbcloud_network::environment::Environment,
    smbcloud_networking::smb_client::SmbClient,
    smbcloud_networking_project::{
        crud_app_deploy_config::get_deploy_config, crud_app_read::get_app,
        crud_project_read::get_project,
    },
    smbcloud_utils::config::Config,
    spinners::Spinner,
    std::{fs, path::Path},
};

pub(crate) async fn get_config(
    env: Environment,
    access_token: Option<&str>,
) -> Result<Config, ErrorResponse> {
    let mut spinner: Spinner = Spinner::new(
        spinners::Spinners::SimpleDotsScrolling,
        format!(
            "  {} {}",
            console::style("◼").cyan(),
            console::style("Loading config…").dim()
        ),
    );

    // Check .smb directory

    // Get .smb/config.toml file path in the current directory
    let config_path = Path::new(".smb/config.toml");
    if !config_path.exists() {
        spinner.stop_and_persist(&succeed_symbol(), succeed_message("Setting up deployment"));
        // Let's guide the user through the setup process
        setup_project(env, access_token).await?;
        spinner = Spinner::new(
            spinners::Spinners::SimpleDotsScrolling,
            format!(
                "  {} {}",
                console::style("◼").cyan(),
                console::style("Loading config…").dim()
            ),
        );
    }

    // Parse toml file
    let config_content: String =
        fs::read_to_string(config_path).map_err(|_| ErrorResponse::Error {
            error_code: ErrorCode::MissingConfig,
            message: ErrorCode::MissingConfig.message(None).to_string(),
        })?;

    let config: Config = match toml::from_str(&config_content) {
        Ok(value) => value,
        Err(e) => {
            println!("Error parsing config: {}", e);
            spinner.stop_and_persist(&fail_symbol(), fail_message("Config unsync."));
            handle_config_error()?
        }
    };
    if let Some(message) = config.app_id_conflict() {
        return Err(ErrorResponse::Error {
            error_code: ErrorCode::InputError,
            message,
        });
    }

    spinner.stop_and_persist(
        " ",
        format!(
            "  {} {}    {}",
            console::style("◼").cyan(),
            console::style("Config").white().bold(),
            console::style(&config.name).dim(),
        ),
    );

    Ok(config)
}

fn handle_config_error() -> Result<Config, ErrorResponse> {
    todo!()
}

pub(crate) async fn overlay_server_config(
    env: Environment,
    access_token: &str,
    config: &mut Config,
) -> bool {
    let Some(app_id) = config.project.deploy_app_id() else {
        return false;
    };

    match get_deploy_config(env, client(), access_token.to_string(), &app_id).await {
        Ok(deploy_config) => {
            if let Some(remote_kind) = deploy_config.kind {
                config.project.kind = Some(remote_kind);
            }
            if let Some(remote_path) = deploy_config.remote_path {
                config.project.path = Some(remote_path);
            }
            if let Some(remote_output_path) = deploy_config.output_path {
                config.project.output = Some(remote_output_path);
            }
            if let Some(remote_build_command) = deploy_config.build_command {
                config.project.compile_cmd = Some(remote_build_command);
            }
            if let Some(remote_install_command) = deploy_config.install_command {
                config.project.install_command = Some(remote_install_command);
            }
            if let Some(remote_binary_name) = deploy_config.binary_name {
                config.project.binary_name = Some(remote_binary_name);
            }
            if let Some(remote_build_target) = deploy_config.build_target {
                config.project.rust_target = Some(remote_build_target);
            }
            if let Some(remote_package_manager) = deploy_config.package_manager {
                config.project.package_manager = Some(remote_package_manager);
            }
            if let Some(remote_pm2_app) = deploy_config.pm2_app {
                config.project.pm2_app = Some(remote_pm2_app);
            }
            if let Some(remote_pm2_env) = deploy_config.pm2_env {
                config.project.pm2_env = Some(remote_pm2_env);
            }
            if let Some(remote_process_manager) = deploy_config.process_manager {
                config.project.process_manager = Some(remote_process_manager);
            }
            if let Some(remote_port) = deploy_config.port {
                config.project.port = Some(remote_port);
            }
            if let Some(remote_shared_lib_path) = deploy_config.shared_lib_path {
                config.project.shared_lib = Some(remote_shared_lib_path);
            }
            if let Some(remote_source_path) = deploy_config.source_path {
                config.project.source_path = Some(remote_source_path);
            }
            if let Some(remote_repository) = deploy_config.repository {
                config.project.repository = Some(remote_repository);
            }
            config.project.runner = deploy_config.runner;
            config.project.deployment_method = deploy_config.deployment_method;
            config.project.deploy_repo_id = deploy_config.deploy_repo_id;
            true
        }
        Err(_) => false,
    }
}

pub(crate) async fn check_project(
    env: Environment,
    access_token: &str,
    id: i32,
) -> Result<(), ErrorResponse> {
    let mut spinner: Spinner = Spinner::new(
        spinners::Spinners::Hamburger,
        format!(
            "  {} {}",
            console::style("◼").cyan(),
            console::style("Validating project…").dim()
        ),
    );
    match get_project(
        env,
        (&SmbClient::Cli, ""),
        access_token.to_string(),
        id.to_string(),
    )
    .await
    {
        Ok(_) => {
            spinner.stop_and_persist(" ", String::new());
            Ok(())
        }
        Err(error) => {
            spinner.stop_and_persist(&fail_symbol(), succeed_message("Project is unsynched"));
            Err(project_error(error))
        }
    }
}

/// The API refuses a project the account cannot see with "Unauthorized", so for
/// the user it is as good as missing. Any other failure (no network, a server
/// error) says nothing about the project and keeps its own message.
fn project_error(error: ErrorResponse) -> ErrorResponse {
    let ErrorResponse::Error { error_code, .. } = &error;
    match error_code {
        ErrorCode::Unauthorized | ErrorCode::ProjectNotFound => ErrorResponse::Error {
            error_code: ErrorCode::ProjectNotFound,
            message: ErrorCode::ProjectNotFound.message(None).to_string(),
        },
        _ => error,
    }
}

/// Stop when the app in `.smb/config.toml` is not one of the project named next
/// to it. The app id alone decides where a deploy goes, so a wrong one would
/// ship this code over another project's app.
pub(crate) async fn check_app_in_project(
    env: Environment,
    access_token: &str,
    project: &Project,
) -> Result<()> {
    let Some(app_id) = project.deploy_app_id() else {
        return Ok(());
    };
    let app = get_app(env, client(), access_token.to_string(), &app_id)
        .await
        .map_err(|ErrorResponse::Error { message, .. }| {
            anyhow!(fail_message(&format!(
                "Could not check which project app {app_id} belongs to: {message}"
            )))
        })?;
    if app_in_project(&app, project.id) {
        return Ok(());
    }
    Err(anyhow!(fail_message(&format!(
        "App {app_id} ({}) belongs to project {}, but .smb/config.toml says project {}. \
         Nothing was deployed. Correct the project id or the app id there.",
        app.name, app.project_id, project.id
    ))))
}

fn app_in_project(app: &App, project_id: i32) -> bool {
    app.project_id == project_id || app.project_ids.contains(&project_id)
}

pub fn credentials(
    config: &Config,
    user: User,
) -> impl FnMut(&str, Option<&str>, CredentialType) -> Result<Cred, Error> + '_ {
    move |_url, _username_from_url, _allowed_types| {
        Cred::ssh_key("git", None, Path::new(&config.ssh_key_path(user.id)), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(project_id: i32, project_ids: &[i32]) -> App {
        serde_json::from_value(serde_json::json!({
            "id": "app-1",
            "name": "web",
            "app_type": 0,
            "runner": 0,
            "project_id": project_id,
            "tenant_id": 1,
            "project_ids": project_ids,
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
        }))
        .expect("an app")
    }

    #[test]
    fn an_app_belongs_to_its_own_and_its_linked_projects() {
        assert!(app_in_project(&app(1, &[]), 1));
        assert!(app_in_project(&app(1, &[1, 2]), 2));
        assert!(!app_in_project(&app(1, &[1, 2]), 3));
    }

    #[test]
    fn only_a_refused_or_missing_project_is_not_found() {
        let code = |error_code| {
            let ErrorResponse::Error { error_code, .. } = project_error(ErrorResponse::Error {
                error_code,
                message: String::new(),
            });
            error_code as i32
        };
        let not_found = ErrorCode::ProjectNotFound as i32;
        assert_eq!(code(ErrorCode::Unauthorized), not_found);
        assert_eq!(code(ErrorCode::ProjectNotFound), not_found);
        assert_eq!(
            code(ErrorCode::NetworkError),
            ErrorCode::NetworkError as i32
        );
    }
}
