use {
    crate::client,
    dialoguer::{console::Term, theme::ColorfulTheme, Select},
    smbcloud_model::{
        app::{App, AppCreate, AppType},
        project::Project,
        runner::Runner,
    },
    smbcloud_network::environment::Environment,
    smbcloud_networking_project::{
        crud_app_create::create_app, crud_app_read::get_apps_by_project,
    },
};

pub async fn resolve_app_for_project(
    env: Environment,
    access_token: &str,
    project: &Project,
    interactive: bool,
) -> Result<Option<App>, smbcloud_model::error_codes::ErrorResponse> {
    let apps = get_apps_by_project(env, client(), access_token.to_string(), project.id).await?;

    if apps.is_empty() {
        return Ok(None);
    }

    if apps.len() == 1 || !interactive {
        return Ok(apps.into_iter().next());
    }

    let labels: Vec<String> = apps
        .iter()
        .map(|app| {
            let source_path = app.source_path.as_deref().unwrap_or(".");
            let repo_name = app
                .deploy_repo
                .as_ref()
                .map(|deploy_repo| deploy_repo.repository.as_str())
                .or(app.repository.as_deref())
                .unwrap_or("no-repo");

            format!("{}  [{}]  {}", app.name, repo_name, source_path)
        })
        .collect();

    let selection = Select::with_theme(&ColorfulTheme::default())
        .with_prompt("Select app target")
        .items(&labels)
        .default(0)
        .interact_on_opt(&Term::stderr())
        .ok()
        .flatten();

    Ok(selection.map(|index| apps[index].clone()))
}

// Runner and repository are passed explicitly because the workspace project no
// longer carries deploy concerns — they belong to the app, the deployable unit.
pub async fn ensure_default_app_for_project(
    env: Environment,
    access_token: &str,
    project: &Project,
    runner: Runner,
    repository: Option<String>,
) -> Result<App, smbcloud_model::error_codes::ErrorResponse> {
    create_app(
        env,
        client(),
        access_token.to_string(),
        AppCreate {
            name: project.name.clone(),
            project_id: project.id,
            app_type: AppType::Web,
            runner,
            deployment_method: project.deployment_method,
            repository,
            description: project.description.clone(),
            deploy_repo_id: None,
            source_path: None,
        },
    )
    .await
}

pub fn merge_project_with_app(project: &Project, app: &App) -> Project {
    let mut deploy_target = project.clone();
    deploy_target.name = app.name.clone();
    deploy_target.description = app
        .description
        .clone()
        .or_else(|| project.description.clone());
    deploy_target.runner = app.runner;
    deploy_target.deployment_method = app.deployment_method;
    deploy_target.repository = app
        .deploy_repo
        .as_ref()
        .map(|deploy_repo| deploy_repo.repository.clone())
        .or_else(|| app.repository.clone())
        .or_else(|| project.repository.clone());
    deploy_target.app_id = None;
    deploy_target.frontend_app_id = Some(app.id.clone());
    deploy_target.deploy_repo_id = app.deploy_repo_id;
    deploy_target.source_path = app.source_path.clone();

    if deploy_target.source.is_none() {
        deploy_target.source = app.source_path.clone();
    }

    deploy_target
}
