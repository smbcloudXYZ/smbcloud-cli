//! An app's environment variables (`/v1/frontend_apps/:id/env_vars`). Replies
//! carry names and dates only. The endpoint that reveals a value is left out on
//! purpose, so no caller of this crate can print one.

use {
    crate::url_builder::build_app_env_vars_url,
    reqwest::{Client, RequestBuilder},
    serde::{Deserialize, Serialize},
    serde_json::json,
    smbcloud_model::error_codes::ErrorResponse,
    smbcloud_network::{
        environment::Environment,
        network::{bearer_value, request},
    },
    smbcloud_networking::{constants::SMB_USER_AGENT, smb_client::SmbClient},
    std::collections::BTreeMap,
};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct EnvVarName {
    pub key: String,
    pub updated_at: Option<String>,
}

#[derive(Deserialize)]
struct EnvVarNames {
    env_var_keys: Vec<EnvVarName>,
}

pub async fn list_env_vars(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: &str,
    app_id: &str,
) -> Result<Vec<EnvVarName>, ErrorResponse> {
    let url = build_app_env_vars_url(env, client, app_id, None);
    send(Client::new().get(url), access_token).await
}

/// Sets the given variables and leaves the others alone.
pub async fn set_env_vars(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: &str,
    app_id: &str,
    vars: &BTreeMap<String, String>,
) -> Result<Vec<EnvVarName>, ErrorResponse> {
    let url = build_app_env_vars_url(env, client, app_id, None);
    send(
        Client::new().put(url).json(&json!({ "vars": vars })),
        access_token,
    )
    .await
}

pub async fn delete_env_var(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: &str,
    app_id: &str,
    key: &str,
) -> Result<Vec<EnvVarName>, ErrorResponse> {
    let url = build_app_env_vars_url(env, client, app_id, Some(key));
    send(Client::new().delete(url), access_token).await
}

async fn send(
    builder: RequestBuilder,
    access_token: &str,
) -> Result<Vec<EnvVarName>, ErrorResponse> {
    let names: EnvVarNames = request(
        builder
            .header("Authorization", bearer_value(access_token))
            .header("User-agent", SMB_USER_AGENT),
    )
    .await?;
    Ok(names.env_var_keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names_with_and_without_a_date() {
        let names: EnvVarNames = serde_json::from_value(json!({
            "env_var_keys": [
                { "key": "A", "updated_at": "2026-01-01T00:00:00Z" },
                { "key": "B", "updated_at": null }
            ]
        }))
        .unwrap();
        assert_eq!(names.env_var_keys[0].key, "A");
        assert_eq!(names.env_var_keys[1].updated_at, None);
    }
}
