use crate::request::{authorized, request_empty};
use reqwest::Method;
use serde::Serialize;
use smbcloud_model::{
    error_codes::ErrorResponse,
    mail::{
        MailBroadcast, MailBroadcastAudienceSummary, MailBroadcastInput, MailBroadcastMetrics,
        MailBroadcastPreview, MailBroadcastTestReceipt,
    },
};
use smbcloud_network::{environment::Environment, network::request};
use smbcloud_networking::smb_client::SmbClient;

#[derive(Serialize)]
struct BroadcastEnvelope {
    broadcast: MailBroadcastInput,
}

#[derive(Serialize)]
struct SendRequest {
    // The API refuses the send if this is no longer how many would get it.
    expected_recipients: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    scheduled_at: Option<String>,
}

pub async fn get_broadcasts(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    mail_app_id: String,
) -> Result<Vec<MailBroadcast>, ErrorResponse> {
    let path = ["v1/mail_apps", &mail_app_id, "broadcasts"];
    request(authorized(env, client, &access_token, Method::GET, &path)).await
}

pub async fn get_broadcast(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    broadcast_id: String,
) -> Result<MailBroadcast, ErrorResponse> {
    let path = ["v1/broadcasts", &broadcast_id];
    request(authorized(env, client, &access_token, Method::GET, &path)).await
}

pub async fn create_broadcast(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    mail_app_id: String,
    broadcast: MailBroadcastInput,
) -> Result<MailBroadcast, ErrorResponse> {
    let path = ["v1/mail_apps", &mail_app_id, "broadcasts"];
    let builder = authorized(env, client, &access_token, Method::POST, &path);
    request(builder.json(&BroadcastEnvelope { broadcast })).await
}

pub async fn update_broadcast(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    broadcast_id: String,
    broadcast: MailBroadcastInput,
) -> Result<MailBroadcast, ErrorResponse> {
    let path = ["v1/broadcasts", &broadcast_id];
    let builder = authorized(env, client, &access_token, Method::PATCH, &path);
    request(builder.json(&BroadcastEnvelope { broadcast })).await
}

pub async fn delete_broadcast(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    broadcast_id: String,
) -> Result<(), ErrorResponse> {
    let path = ["v1/broadcasts", &broadcast_id];
    request_empty(authorized(
        env,
        client,
        &access_token,
        Method::DELETE,
        &path,
    ))
    .await
}

pub async fn get_audience_summary(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    broadcast_id: String,
) -> Result<MailBroadcastAudienceSummary, ErrorResponse> {
    let path = ["v1/broadcasts", &broadcast_id, "audience_summary"];
    request(authorized(env, client, &access_token, Method::GET, &path)).await
}

pub async fn get_preview(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    broadcast_id: String,
) -> Result<MailBroadcastPreview, ErrorResponse> {
    let path = ["v1/broadcasts", &broadcast_id, "preview"];
    request(authorized(env, client, &access_token, Method::GET, &path)).await
}

/// Sends the broadcast to the signed-in person only.
pub async fn send_test(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    broadcast_id: String,
) -> Result<MailBroadcastTestReceipt, ErrorResponse> {
    let path = ["v1/broadcasts", &broadcast_id, "test"];
    request(authorized(env, client, &access_token, Method::POST, &path)).await
}

pub async fn send_broadcast(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    broadcast_id: String,
    expected_recipients: u64,
    scheduled_at: Option<String>,
) -> Result<MailBroadcast, ErrorResponse> {
    let path = ["v1/broadcasts", &broadcast_id, "send"];
    let builder = authorized(env, client, &access_token, Method::POST, &path);
    request(builder.json(&SendRequest {
        expected_recipients,
        scheduled_at,
    }))
    .await
}

pub async fn cancel_broadcast(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    broadcast_id: String,
) -> Result<MailBroadcast, ErrorResponse> {
    let path = ["v1/broadcasts", &broadcast_id, "cancel"];
    request(authorized(env, client, &access_token, Method::POST, &path)).await
}

pub async fn get_metrics(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    broadcast_id: String,
) -> Result<MailBroadcastMetrics, ErrorResponse> {
    let path = ["v1/broadcasts", &broadcast_id, "metrics"];
    request(authorized(env, client, &access_token, Method::GET, &path)).await
}
