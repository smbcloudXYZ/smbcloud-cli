use {
    crate::url_builder::build_app_deploy_config_url,
    reqwest::{Client, StatusCode},
    smbcloud_model::{
        deploy_config::DeployConfig,
        error_codes::{ErrorCode, ErrorResponse},
    },
    smbcloud_network::{
        environment::Environment,
        network::{bearer_value, parse_error_response, request},
    },
    smbcloud_networking::{constants::SMB_USER_AGENT, smb_client::SmbClient},
    std::time::Duration,
};

/// `GET /v1/apps/:app_id/deploy_config`. An app's own deploy token may call
/// this, so a CI job can learn the app's
/// `publish_target` without a user session.
///
/// A 401 or 403 comes back as `ErrorCode::Unauthorized` and a 404 as
/// `ErrorCode::ProjectNotFound`, whatever the body says, so the caller can tell
/// a refused token from a missing app.
pub async fn get_app_deploy_config(
    environment: Environment,
    client: (&SmbClient, &str),
    access_token: &str,
    app_id: &str,
) -> Result<DeployConfig, ErrorResponse> {
    let http = Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|_| ErrorResponse::Error {
            error_code: ErrorCode::NetworkError,
            message: ErrorCode::NetworkError.message(None).to_string(),
        })?;
    let builder = http
        .get(build_app_deploy_config_url(environment, client, app_id))
        .header("Authorization", bearer_value(access_token))
        .header("User-agent", SMB_USER_AGENT);
    let response = builder.send().await.map_err(|_| ErrorResponse::Error {
        error_code: ErrorCode::NetworkError,
        message: ErrorCode::NetworkError.message(None).to_string(),
    })?;
    match response.status() {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(ErrorResponse::Error {
            error_code: ErrorCode::Unauthorized,
            message: ErrorCode::Unauthorized.message(None).to_string(),
        }),
        StatusCode::NOT_FOUND => Err(ErrorResponse::Error {
            error_code: ErrorCode::ProjectNotFound,
            message: ErrorCode::ProjectNotFound.message(None).to_string(),
        }),
        status if status.is_success() => response.json().await.map_err(|_| ErrorResponse::Error {
            error_code: ErrorCode::ParseError,
            message: ErrorCode::ParseError.message(None).to_string(),
        }),
        _ => parse_error_response(response).await,
    }
}

/// The same settings read with a signed-in user's session.
pub async fn get_deploy_config(
    environment: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    app_id: &str,
) -> Result<DeployConfig, ErrorResponse> {
    let url = build_app_deploy_config_url(environment, client, app_id);
    let builder = Client::new()
        .get(url)
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}
