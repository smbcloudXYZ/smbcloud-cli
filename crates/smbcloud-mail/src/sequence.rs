use crate::request::{authorized, request_empty};
use reqwest::Method;
use serde::Serialize;
use smbcloud_model::{
    error_codes::ErrorResponse,
    mail::{MailSequence, MailSequenceInput},
};
use smbcloud_network::{environment::Environment, network::request};
use smbcloud_networking::smb_client::SmbClient;

#[derive(Serialize)]
struct SequenceEnvelope {
    sequence: MailSequenceInput,
}

pub async fn get_sequences(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    mail_app_id: String,
) -> Result<Vec<MailSequence>, ErrorResponse> {
    let path = ["v1/mail_apps", &mail_app_id, "sequences"];
    request(authorized(env, client, &access_token, Method::GET, &path)).await
}

pub async fn get_sequence(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    sequence_id: String,
) -> Result<MailSequence, ErrorResponse> {
    let path = ["v1/sequences", &sequence_id];
    request(authorized(env, client, &access_token, Method::GET, &path)).await
}

pub async fn create_sequence(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    mail_app_id: String,
    sequence: MailSequenceInput,
) -> Result<MailSequence, ErrorResponse> {
    let path = ["v1/mail_apps", &mail_app_id, "sequences"];
    let builder = authorized(env, client, &access_token, Method::POST, &path);
    request(builder.json(&SequenceEnvelope { sequence })).await
}

pub async fn update_sequence(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    sequence_id: String,
    sequence: MailSequenceInput,
) -> Result<MailSequence, ErrorResponse> {
    let path = ["v1/sequences", &sequence_id];
    let builder = authorized(env, client, &access_token, Method::PATCH, &path);
    request(builder.json(&SequenceEnvelope { sequence })).await
}

pub async fn delete_sequence(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    sequence_id: String,
) -> Result<(), ErrorResponse> {
    let path = ["v1/sequences", &sequence_id];
    request_empty(authorized(
        env,
        client,
        &access_token,
        Method::DELETE,
        &path,
    ))
    .await
}
