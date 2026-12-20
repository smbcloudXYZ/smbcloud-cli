//! Custom domains of a frontend app (`/v1/frontend_apps/:id/domains`). Every
//! call answers with the whole list, `{domains, server, available}`, kept as
//! JSON so new fields from the API pass through unchanged.

use crate::url_builder::build_frontend_app_domains_url;
use reqwest::Client;
use serde_json::{json, Value};
use smbcloud_model::error_codes::ErrorResponse;
use smbcloud_network::{environment::Environment, network::request};
use smbcloud_networking::{constants::SMB_USER_AGENT, smb_client::SmbClient};

/// Lists the app's domains; unverified ones are rechecked by the API.
pub async fn list_app_domains(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    frontend_app_id: &str,
) -> Result<Value, ErrorResponse> {
    let url = build_frontend_app_domains_url(env, client, frontend_app_id, None, None);
    request(
        Client::new()
            .get(url)
            .header("Authorization", access_token)
            .header("User-agent", SMB_USER_AGENT),
    )
    .await
}

/// Adds a name the app's project has verified. `with_www_redirect` on an apex
/// also adds `www.<apex>` redirecting to it.
pub async fn add_app_domain(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    frontend_app_id: &str,
    name: &str,
    with_www_redirect: bool,
) -> Result<Value, ErrorResponse> {
    let url = build_frontend_app_domains_url(env, client, frontend_app_id, None, None);
    request(
        Client::new()
            .post(url)
            .header("Authorization", access_token)
            .header("User-agent", SMB_USER_AGENT)
            .json(&add_body(name, with_www_redirect)),
    )
    .await
}

/// Rechecks one domain's DNS now.
pub async fn verify_app_domain(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    frontend_app_id: &str,
    domain_id: i64,
) -> Result<Value, ErrorResponse> {
    let url = build_frontend_app_domains_url(
        env,
        client,
        frontend_app_id,
        Some(domain_id),
        Some("verify"),
    );
    request(
        Client::new()
            .post(url)
            .header("Authorization", access_token)
            .header("User-agent", SMB_USER_AGENT),
    )
    .await
}

/// Removes a domain from the app; domains redirecting to it serve the app again.
pub async fn remove_app_domain(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    frontend_app_id: &str,
    domain_id: i64,
) -> Result<Value, ErrorResponse> {
    let url = build_frontend_app_domains_url(env, client, frontend_app_id, Some(domain_id), None);
    request(
        Client::new()
            .delete(url)
            .header("Authorization", access_token)
            .header("User-agent", SMB_USER_AGENT),
    )
    .await
}

fn add_body(name: &str, with_www_redirect: bool) -> Value {
    json!({ "name": name, "with_www_redirect": with_www_redirect })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_sends_the_name_and_the_www_flag() {
        assert_eq!(
            add_body("splitfire.se", true),
            json!({ "name": "splitfire.se", "with_www_redirect": true })
        );
    }
}
