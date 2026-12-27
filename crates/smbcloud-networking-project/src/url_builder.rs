use {
    smbcloud_network::environment::Environment,
    smbcloud_networking::{smb_base_url_builder, smb_client::SmbClient},
};

pub(crate) fn build_deploy_repos_url(env: Environment, client: (&SmbClient, &str)) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/deploy_repos");
    url_builder.build()
}

pub(crate) fn build_frontend_apps_url(env: Environment, client: (&SmbClient, &str)) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/frontend_apps");
    url_builder.build()
}

pub(crate) fn build_frontend_apps_by_project_url(
    env: Environment,
    client: (&SmbClient, &str),
    project_id: i32,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/frontend_apps");
    url_builder.add_param("project_id", &project_id.to_string());
    url_builder.build()
}

pub(crate) fn build_frontend_app_url(
    env: Environment,
    client: (&SmbClient, &str),
    frontend_app_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/frontend_apps");
    url_builder.add_route(frontend_app_id);
    url_builder.build()
}

pub(crate) fn build_frontend_app_update_deploy_config_url(
    env: Environment,
    client: (&SmbClient, &str),
    frontend_app_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/frontend_apps");
    url_builder.add_route(frontend_app_id);
    url_builder.build()
}

pub(crate) fn build_frontend_app_deploy_config_url(
    env: Environment,
    client: (&SmbClient, &str),
    frontend_app_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/frontend_apps");
    url_builder.add_route(frontend_app_id);
    url_builder.add_route("deploy_config");
    url_builder.build()
}

pub(crate) fn build_app_deploy_config_url(
    env: Environment,
    client: (&SmbClient, &str),
    app_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/apps");
    url_builder.add_route(app_id);
    url_builder.add_route("deploy_config");
    url_builder.build()
}

pub(crate) fn build_artifact_deployments_url(
    env: Environment,
    client: (&SmbClient, &str),
    app_id: &str,
    tail: Option<&str>,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/apps");
    url_builder.add_route(app_id);
    url_builder.add_route("artifact_deployments");
    if let Some(tail) = tail {
        url_builder.add_route(tail);
    }
    url_builder.build()
}

// Private functions

pub(crate) fn build_project_url(env: Environment, client: (&SmbClient, &str)) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/projects");
    url_builder.build()
}

pub(crate) fn build_project_url_with_id(
    env: Environment,
    client: (&SmbClient, &str),
    id: String,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/projects");
    url_builder.add_route(id.as_str());
    url_builder.build()
}

pub(crate) fn build_project_transfer_url(
    env: Environment,
    client: (&SmbClient, &str),
    id: String,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/projects");
    url_builder.add_route(id.as_str());
    url_builder.add_route("transfer");
    url_builder.build()
}

pub(crate) fn build_project_deployment_index(
    env: Environment,
    client: (&SmbClient, &str),
    project_id: String,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/projects");
    url_builder.add_route(project_id.as_str());
    url_builder.add_route("deployment");
    url_builder.build()
}

pub(crate) fn build_project_deployment(
    env: Environment,
    client: (&SmbClient, &str),
    project_id: String,
    id: String,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/projects");
    url_builder.add_route(project_id.as_str());
    url_builder.add_route("deployment");
    url_builder.add_route(id.as_str());
    url_builder.build()
}

/// `/v1/frontend_apps/:id/domains`, plus `/:domain_id` and an optional action.
pub(crate) fn build_frontend_app_domains_url(
    env: Environment,
    client: (&SmbClient, &str),
    frontend_app_id: &str,
    domain_id: Option<i64>,
    action: Option<&str>,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/frontend_apps");
    url_builder.add_route(frontend_app_id);
    url_builder.add_route("domains");
    if let Some(domain_id) = domain_id {
        url_builder.add_route(&domain_id.to_string());
    }
    if let Some(action) = action {
        url_builder.add_route(action);
    }
    url_builder.build()
}

/// `/v1/frontend_apps/:id/env_vars`, plus an optional `/:key`.
pub(crate) fn build_app_env_vars_url(
    env: Environment,
    client: (&SmbClient, &str),
    app_id: &str,
    key: Option<&str>,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/frontend_apps");
    url_builder.add_route(app_id);
    url_builder.add_route("env_vars");
    if let Some(key) = key {
        url_builder.add_route(key);
    }
    url_builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_project_filter_joins_the_existing_query_string() {
        let url = build_frontend_apps_by_project_url(
            Environment::Production,
            (&SmbClient::Cli, "secret"),
            1412,
        );
        assert_eq!(url.matches('?').count(), 1, "{url}");
        assert!(url.contains("project_id=1412"), "{url}");
        assert!(
            url.contains("client_secret=secret&") || url.ends_with("client_secret=secret"),
            "{url}"
        );
    }
}
