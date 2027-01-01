use crate::cloud_auth::{
    request::request_empty,
    url_builder::{build_auth_app_url, build_auth_apps_url, build_auth_clients_url},
};
use reqwest::Client;
use serde::Serialize;
use smbcloud_model::{
    app_auth::{AuthApp, AuthAppClient, AuthAppCreate, AuthAppUpdate, BrandingUpdate},
    error_codes::{ErrorCode, ErrorResponse},
};
use smbcloud_network::{environment::Environment, network::request};
use smbcloud_networking::{constants::SMB_USER_AGENT, smb_client::SmbClient};

#[derive(Serialize)]
struct AuthAppEnvelope<T> {
    auth_app: T,
}

pub async fn get_auth_apps(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    project_id: Option<String>,
) -> Result<Vec<AuthApp>, ErrorResponse> {
    let builder = Client::new()
        .get(build_auth_apps_url(env, client, project_id.as_deref()))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn get_auth_app(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    auth_app_id: String,
) -> Result<AuthApp, ErrorResponse> {
    let builder = Client::new()
        .get(build_auth_app_url(env, client, &auth_app_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn create_auth_app(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    auth_app: AuthAppCreate,
) -> Result<AuthApp, ErrorResponse> {
    let builder = Client::new()
        .post(build_auth_apps_url(env, client, None))
        .json(&AuthAppEnvelope { auth_app })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn update_auth_app(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    auth_app_id: String,
    auth_app: AuthAppUpdate,
) -> Result<AuthApp, ErrorResponse> {
    let builder = Client::new()
        .put(build_auth_app_url(env, client, &auth_app_id))
        .json(&AuthAppEnvelope { auth_app })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn update_auth_app_branding(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    auth_app_id: String,
    branding: BrandingUpdate,
) -> Result<AuthApp, ErrorResponse> {
    let builder = Client::new()
        .put(build_auth_app_url(env, client, &auth_app_id))
        .json(&AuthAppEnvelope { auth_app: branding })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

#[derive(Serialize)]
struct OauthClientEnvelope {
    oauth_client: BrandingUpdate,
}

pub async fn get_auth_clients(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    auth_app_id: String,
) -> Result<Vec<AuthAppClient>, ErrorResponse> {
    let builder = Client::new()
        .get(build_auth_clients_url(env, client, &auth_app_id, None))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

/// Changes one OAuth client's branding. `client_id` is the public `auc_…` one;
/// the API addresses a client by its record id, so that is looked up first.
pub async fn update_auth_client_branding(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    auth_app_id: String,
    client_id: &str,
    branding: BrandingUpdate,
) -> Result<AuthAppClient, ErrorResponse> {
    let clients = get_auth_clients(env, client, access_token.clone(), auth_app_id.clone()).await?;
    let record_id = clients
        .iter()
        .find(|candidate| candidate.client_id == client_id)
        .map(|found| found.id)
        .ok_or_else(|| ErrorResponse::Error {
            error_code: ErrorCode::InputError,
            message: format!("This Auth app has no OAuth client {client_id}."),
        })?;
    let builder = Client::new()
        .patch(build_auth_clients_url(
            env,
            client,
            &auth_app_id,
            Some(record_id),
        ))
        .json(&OauthClientEnvelope {
            oauth_client: branding,
        })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn delete_auth_app(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    auth_app_id: String,
) -> Result<(), ErrorResponse> {
    let builder = Client::new()
        .delete(build_auth_app_url(env, client, &auth_app_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request_empty(builder).await
}
