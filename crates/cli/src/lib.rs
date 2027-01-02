use smbcloud_networking::smb_client::SmbClient;

pub mod account;
pub mod account_context;
pub mod accounts;
pub mod admin_settings;
pub mod agent;
pub mod analytics;
pub mod ci;
pub mod cli;
#[path = "cloud-auth/mod.rs"]
pub mod cloud_auth;
pub mod controlkit;
pub mod crm;
#[path = "cloud-deploy/mod.rs"]
pub mod deploy;
pub mod domains;
pub mod domains_dns;
pub mod flags;
pub mod gresiq;
pub mod interface;
#[path = "cloud-mail/mod.rs"]
pub mod mail;
pub mod mcp;
mod mcp_session;
pub mod onboarding;
pub mod private_file;
pub mod project;
pub mod project_accounts;
pub mod run;
mod session_config;
pub mod storage;
pub mod tenant;
mod token;
pub mod ui;

/// The client the API sees. `CLI_CLIENT_SECRET` is optional at compile time: the
/// CLI is a public client, and an empty secret is left out of the request.
pub(crate) fn client() -> (&'static SmbClient, &'static str) {
    let secret = option_env!("CLI_CLIENT_SECRET").unwrap_or_default();
    (&SmbClient::Cli, secret)
}
