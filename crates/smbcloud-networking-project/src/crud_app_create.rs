use {
    crate::url_builder::build_apps_url,
    reqwest::Client,
    smbcloud_model::{
        app::{App, AppCreate},
        error_codes::ErrorResponse,
    },
    smbcloud_network::{environment::Environment, network::request},
    smbcloud_networking::{constants::SMB_USER_AGENT, smb_client::SmbClient},
};

pub async fn create_app(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    payload: AppCreate,
) -> Result<App, ErrorResponse> {
    let builder = Client::new()
        .post(build_apps_url(env, client))
        .json(&payload)
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}
