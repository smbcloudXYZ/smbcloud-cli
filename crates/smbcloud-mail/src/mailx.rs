//! Sending from an inbox with the `smb login` session, as the MailX app does.

use crate::url_builder::{build_mailx_apps_url, build_mailx_send_url};
use reqwest::{Client, RequestBuilder};
use serde::Serialize;
use serde_json::Value;
use smbcloud_model::{
    error_codes::{ErrorCode, ErrorResponse},
    mail::{MailInboxMessage, MailInboxSendReceipt, MailxApp},
};
use smbcloud_network::{
    environment::Environment,
    network::{log_send_error, request},
};
use smbcloud_networking::{constants::SMB_USER_AGENT, smb_client::SmbClient};

#[derive(Serialize)]
struct MailMessageEnvelope {
    mail_message: MailInboxMessage,
}

/// The Mail apps holding an inbox this login may send from.
pub async fn get_mailx_apps(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
) -> Result<Vec<MailxApp>, ErrorResponse> {
    let builder = Client::new()
        .get(build_mailx_apps_url(env, client))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn send_inbox_message(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    mail_app_id: &str,
    inbox_id: &str,
    mail_message: MailInboxMessage,
) -> Result<MailInboxSendReceipt, ErrorResponse> {
    let builder = Client::new()
        .post(build_mailx_send_url(env, client, mail_app_id, inbox_id))
        .json(&MailMessageEnvelope { mail_message })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    send(builder).await
}

/// The send endpoint answers some refusals with `message` alone, which the
/// shared request helper reports as a parse error. Keep the API's own words.
async fn send(builder: RequestBuilder) -> Result<MailInboxSendReceipt, ErrorResponse> {
    let network_error = || ErrorResponse::Error {
        error_code: ErrorCode::NetworkError,
        message: ErrorCode::NetworkError.message(None).to_string(),
    };
    let response = builder.send().await.map_err(|error| {
        log_send_error(&error);
        network_error()
    })?;
    let status = response.status();
    let body = response.text().await.map_err(|_| network_error())?;
    if status.is_success() {
        return serde_json::from_str(&body).map_err(|_| ErrorResponse::Error {
            error_code: ErrorCode::ParseError,
            message: ErrorCode::ParseError.message(None).to_string(),
        });
    }
    Err(refusal(status.as_u16(), &body))
}

fn refusal(status: u16, body: &str) -> ErrorResponse {
    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| value.get("message")?.as_str().map(String::from))
        .unwrap_or_else(|| format!("The server answered with status {status}."));
    ErrorResponse::Error {
        error_code: ErrorCode::InputError,
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_keeps_the_api_message() {
        let ErrorResponse::Error { message, .. } =
            refusal(422, r#"{"message":"Add at least one recipient."}"#);
        assert_eq!(message, "Add at least one recipient.");
    }

    #[test]
    fn an_unreadable_refusal_names_the_status() {
        let ErrorResponse::Error { message, .. } = refusal(502, "<html>");
        assert_eq!(message, "The server answered with status 502.");
    }
}
