//! An Auth app's sending domain. The same calls back `smb auth sending` and the
//! `auth_sending_*` MCP tools.

use crate::{
    ci::is_ci,
    client,
    cloud_auth::url_builder::build_auth_sending_url,
    flags::{authorized, send},
    ui::prompt::{input_optional, password},
};
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::Serialize;
use smbcloud_model::app_auth::SendingDomainStatus;
use smbcloud_network::environment::Environment;
use std::io::IsTerminal;

const API_USER_ENV: &str = "NAMECHEAP_API_USER";
const API_KEY_ENV: &str = "NAMECHEAP_API_KEY";
const USERNAME_ENV: &str = "NAMECHEAP_USERNAME";

/// A Namecheap login sent with one publish call. Without one the API uses the
/// login the team saved.
#[derive(Serialize, PartialEq, Eq)]
pub(crate) struct NamecheapLogin {
    api_user: String,
    api_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SendingAction {
    Setup,
    Enable,
    Disable,
}

impl SendingAction {
    fn route(self) -> &'static str {
        match self {
            Self::Setup => "provision",
            Self::Enable => "enable",
            Self::Disable => "disable",
        }
    }
}

pub(crate) async fn sending_status(
    env: Environment,
    token: &str,
    auth_app_id: &str,
) -> Result<SendingDomainStatus> {
    let url = build_auth_sending_url(env, client(), auth_app_id, None);
    send(authorized(Client::new().get(url), token)).await
}

pub(crate) async fn change_sending(
    env: Environment,
    token: &str,
    auth_app_id: &str,
    action: SendingAction,
) -> Result<SendingDomainStatus> {
    let url = build_auth_sending_url(env, client(), auth_app_id, Some(action.route()));
    send(authorized(Client::new().post(url), token)).await
}

/// Writes the records into the team's Namecheap zone.
pub(crate) async fn publish_to_namecheap(
    env: Environment,
    token: &str,
    auth_app_id: &str,
    login: Option<&NamecheapLogin>,
) -> Result<SendingDomainStatus> {
    let url = build_auth_sending_url(env, client(), auth_app_id, Some("namecheap"));
    let request = authorized(Client::new().post(url), token);
    send(match login {
        Some(login) => request.json(login),
        None => request,
    })
    .await
}

fn login_from(
    api_user: Option<String>,
    api_key: Option<String>,
    username: Option<String>,
) -> Result<Option<NamecheapLogin>> {
    let present = |value: Option<String>| {
        value
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    match (present(api_user), present(api_key)) {
        (Some(api_user), Some(api_key)) => Ok(Some(NamecheapLogin {
            api_user,
            api_key,
            username: present(username),
        })),
        (None, None) => Ok(None),
        _ => Err(anyhow!(
            "Set both {API_USER_ENV} and {API_KEY_ENV}, or neither to use the team's saved login."
        )),
    }
}

/// The login from the environment. Never an argument: a key on the command line
/// lands in shell history and in the process list.
pub(crate) fn login_from_environment() -> Result<Option<NamecheapLogin>> {
    login_from(
        std::env::var(API_USER_ENV).ok(),
        std::env::var(API_KEY_ENV).ok(),
        std::env::var(USERNAME_ENV).ok(),
    )
}

/// The environment first, then a prompt on a terminal. An empty answer means
/// the team's saved login.
pub(crate) fn login_from_environment_or_prompt() -> Result<Option<NamecheapLogin>> {
    if let Some(login) = login_from_environment()? {
        return Ok(Some(login));
    }
    if is_ci() || !std::io::stdin().is_terminal() {
        return Ok(None);
    }
    let api_user = input_optional("Namecheap API user (empty for the team's saved login)", "")?;
    if api_user.trim().is_empty() {
        return Ok(None);
    }
    let api_key = password("Namecheap API key")?;
    login_from(Some(api_user), Some(api_key), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str) -> Option<String> {
        Some(text.to_string())
    }

    #[test]
    fn a_login_needs_both_halves_or_neither() -> Result<()> {
        assert!(login_from(None, None, None)?.is_none());
        assert!(login_from(value(" "), value(""), None)?.is_none());
        assert!(login_from(value("user"), None, None).is_err());
        assert!(login_from(None, value("key"), None).is_err());
        Ok(())
    }

    #[test]
    fn a_login_sends_the_username_only_when_set() -> Result<()> {
        let login = login_from(value("user\n"), value("key"), value(""))?;
        assert_eq!(
            serde_json::to_value(login)?,
            serde_json::json!({ "api_user": "user", "api_key": "key" })
        );
        Ok(())
    }
}
