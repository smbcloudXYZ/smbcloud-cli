//! What a refused request means for the account that sent it.

use {
    crate::{
        account_context, accounts::Accounts, client, deploy::process_deploy_artifact::env_token,
        token::get_smb_token::get_smb_token,
    },
    smbcloud_auth::me::me,
    smbcloud_model::error_codes::{ErrorCode, ErrorResponse},
    smbcloud_network::environment::Environment,
};

/// Explain a request the API refused, or `None` when `error` is something else.
///
/// The API answers "Unauthorized" both for an expired session and for something
/// this account may not touch, so the account itself is looked up to tell them
/// apart. Stored logins are never changed here: one refused request must not
/// sign anyone out, or leave the next command running as another account.
pub async fn explain_refusal(env: Environment, error: &anyhow::Error) -> Option<String> {
    // A deploy token is not a session, and `smb deploy` words its own errors.
    if !is_refusal(error) || env_token().is_some() {
        return None;
    }
    let token = get_smb_token(env).ok()?;
    let accounts = Accounts::load(&Accounts::dir(env).ok()?).ok()?;
    let email = account_context::current(&accounts)
        .ok()?
        .map(|(_, account)| account.email.clone());
    match me(env, client(), &token).await {
        Ok(user) => Some(format!("{} is not allowed to do this.", user.email)),
        Err(error) if is_unauthorized(&error) => Some(match email {
            Some(email) => {
                format!("The session of {email} has expired. Run `smb login` to renew it.")
            }
            None => "Your session has expired. Run `smb login` again.".to_string(),
        }),
        Err(_) => None,
    }
}

pub(crate) fn is_unauthorized(error: &ErrorResponse) -> bool {
    let ErrorResponse::Error { error_code, .. } = error;
    matches!(error_code, ErrorCode::Unauthorized)
}

/// Some commands pass the API's error on. Others keep only its text: either the
/// message or the whole error written out.
fn is_refusal(error: &anyhow::Error) -> bool {
    let text = error.to_string();
    error
        .downcast_ref::<ErrorResponse>()
        .is_some_and(is_unauthorized)
        || text.contains(&ErrorCode::Unauthorized.message(None).to_string())
        || text.contains("error_code: Unauthorized")
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::anyhow;

    fn api_error(error_code: ErrorCode) -> anyhow::Error {
        ErrorResponse::Error {
            error_code,
            message: "No.".to_string(),
        }
        .into()
    }

    #[test]
    fn a_refusal_is_known_by_its_code_or_its_text() {
        assert!(is_refusal(&api_error(ErrorCode::Unauthorized)));
        assert!(is_refusal(&anyhow!("Failed: Unauthorized access.")));
        let written_out = api_error(ErrorCode::Unauthorized).to_string();
        assert!(is_refusal(&anyhow!(written_out)));
        assert!(!is_refusal(&api_error(ErrorCode::NetworkError)));
        assert!(!is_refusal(&anyhow!("Something else.")));
    }
}
