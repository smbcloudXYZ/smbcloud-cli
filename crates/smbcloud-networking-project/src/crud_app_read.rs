use {
    crate::url_builder::{build_app_url, build_apps_by_project_url},
    reqwest::Client,
    smbcloud_model::{app::App, error_codes::ErrorResponse},
    smbcloud_network::{environment::Environment, network::request},
    smbcloud_networking::{constants::SMB_USER_AGENT, smb_client::SmbClient},
};

pub async fn get_apps_by_project(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    project_id: i32,
) -> Result<Vec<App>, ErrorResponse> {
    // The base URL already carries the client credentials as query parameters, so the
    // project filter must be added to the same query string, not after a second `?`.
    let url = build_apps_by_project_url(env, client, project_id);
    let builder = Client::new()
        .get(url)
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn get_app(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    app_id: &str,
) -> Result<App, ErrorResponse> {
    let builder = Client::new()
        .get(build_app_url(env, client, app_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}
