use crate::request::{authorized, request_empty};
use reqwest::Method;
use serde::Serialize;
use smbcloud_model::{
    error_codes::ErrorResponse,
    mail::{
        MailAudience, MailAudienceCreate, MailContact, MailContactCreate, MailContactImport,
        MailContactImportResult,
    },
};
use smbcloud_network::{environment::Environment, network::request};
use smbcloud_networking::smb_client::SmbClient;

#[derive(Serialize)]
struct AudienceEnvelope {
    audience: MailAudienceCreate,
}

#[derive(Serialize)]
struct ContactEnvelope {
    contact: MailContactCreate,
}

pub async fn get_audiences(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    mail_app_id: String,
) -> Result<Vec<MailAudience>, ErrorResponse> {
    let path = ["v1/mail_apps", &mail_app_id, "audiences"];
    request(authorized(env, client, &access_token, Method::GET, &path)).await
}

pub async fn create_audience(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    mail_app_id: String,
    audience: MailAudienceCreate,
) -> Result<MailAudience, ErrorResponse> {
    let path = ["v1/mail_apps", &mail_app_id, "audiences"];
    let builder = authorized(env, client, &access_token, Method::POST, &path);
    request(builder.json(&AudienceEnvelope { audience })).await
}

pub async fn delete_audience(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    audience_id: String,
) -> Result<(), ErrorResponse> {
    let path = ["v1/audiences", &audience_id];
    request_empty(authorized(
        env,
        client,
        &access_token,
        Method::DELETE,
        &path,
    ))
    .await
}

pub async fn get_contacts(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    audience_id: String,
) -> Result<Vec<MailContact>, ErrorResponse> {
    let path = ["v1/audiences", &audience_id, "contacts"];
    request(authorized(env, client, &access_token, Method::GET, &path)).await
}

pub async fn create_contact(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    audience_id: String,
    contact: MailContactCreate,
) -> Result<MailContact, ErrorResponse> {
    let path = ["v1/audiences", &audience_id, "contacts"];
    let builder = authorized(env, client, &access_token, Method::POST, &path);
    request(builder.json(&ContactEnvelope { contact })).await
}

pub async fn import_contacts(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    audience_id: String,
    import: MailContactImport,
) -> Result<MailContactImportResult, ErrorResponse> {
    let path = ["v1/audiences", &audience_id, "contacts", "import"];
    let builder = authorized(env, client, &access_token, Method::POST, &path);
    request(builder.json(&import)).await
}

pub async fn delete_contact(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    contact_id: String,
) -> Result<(), ErrorResponse> {
    let path = ["v1/contacts", &contact_id];
    request_empty(authorized(
        env,
        client,
        &access_token,
        Method::DELETE,
        &path,
    ))
    .await
}
