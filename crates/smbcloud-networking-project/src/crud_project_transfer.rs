use crate::url_builder::build_project_transfer_url;
use reqwest::Client;
use smbcloud_model::{error_codes::ErrorResponse, project::Project};
use smbcloud_network::{environment::Environment, network::request};
use smbcloud_networking::{constants::SMB_USER_AGENT, smb_client::SmbClient};

/// Moves a project, with everything under it, to another tenant. The caller
/// must be an owner or admin of both.
pub async fn transfer_project(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    project_id: String,
    tenant_id: i32,
) -> Result<Project, ErrorResponse> {
    let builder = Client::new()
        .post(build_project_transfer_url(env, client, project_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT)
        .json(&serde_json::json!({ "tenant_id": tenant_id }));
    request(builder).await
}
