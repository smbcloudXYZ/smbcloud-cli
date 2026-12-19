use crate::url_builder::build_mail_dns_url;
use reqwest::Client;
use serde::Serialize;
use smbcloud_model::{error_codes::ErrorResponse, mail::MailDns};
use smbcloud_network::{environment::Environment, network::request};
use smbcloud_networking::{constants::SMB_USER_AGENT, smb_client::SmbClient};

#[derive(Serialize)]
struct PublishBody {
    optional: bool,
}

/// The DNS records the Mail app's domain needs. No lookups are made.
pub async fn get_mail_dns(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    mail_app_id: String,
) -> Result<MailDns, ErrorResponse> {
    let builder = Client::new()
        .get(build_mail_dns_url(env, client, &mail_app_id, None))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

/// Looks every record up at the domain's nameservers and on public DNS.
pub async fn check_mail_dns(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    mail_app_id: String,
) -> Result<MailDns, ErrorResponse> {
    let builder = Client::new()
        .post(build_mail_dns_url(env, client, &mail_app_id, Some("check")))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

/// Adds the missing records where the registrar has a DNS API. Never replaces
/// a record that is already there. `optional` also adds SPF and DMARC.
pub async fn publish_mail_dns(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    mail_app_id: String,
    optional: bool,
) -> Result<MailDns, ErrorResponse> {
    let builder = Client::new()
        .post(build_mail_dns_url(
            env,
            client,
            &mail_app_id,
            Some("publish"),
        ))
        .json(&PublishBody { optional })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}
