use {
    smbcloud_network::environment::Environment,
    smbcloud_networking::{smb_base_url_builder, smb_client::SmbClient},
};

pub(crate) fn build_auth_apps_url(
    env: Environment,
    client: (&SmbClient, &str),
    project_id: Option<&str>,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/auth_apps");
    if let Some(project_id) = project_id {
        url_builder.add_param("project_id", project_id);
    }
    url_builder.build()
}

/// `outbound_config` under an Auth app, optionally with one of its actions.
pub(crate) fn build_auth_sending_url(
    env: Environment,
    client: (&SmbClient, &str),
    auth_app_id: &str,
    action: Option<&str>,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/auth_apps");
    url_builder.add_route(auth_app_id);
    url_builder.add_route("outbound_config");
    if let Some(action) = action {
        url_builder.add_route(action);
    }
    url_builder.build()
}

pub(crate) fn build_auth_app_url(
    env: Environment,
    client: (&SmbClient, &str),
    auth_app_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/auth_apps");
    url_builder.add_route(auth_app_id);
    url_builder.build()
}

/// `oauth_clients` under an Auth app, optionally one of them by its record id.
pub(crate) fn build_auth_clients_url(
    env: Environment,
    client: (&SmbClient, &str),
    auth_app_id: &str,
    record_id: Option<i64>,
) -> String {
    let record_id = record_id.map(|id| id.to_string());
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/auth_apps");
    url_builder.add_route(auth_app_id);
    url_builder.add_route("oauth_clients");
    if let Some(record_id) = record_id.as_deref() {
        url_builder.add_route(record_id);
    }
    url_builder.build()
}
