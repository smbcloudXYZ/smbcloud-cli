use {
    crate::{account::session::is_unauthorized, client, token::get_smb_token::get_smb_token},
    smbcloud_auth::me::me,
    smbcloud_model::error_codes::ErrorResponse,
    smbcloud_network::environment::Environment,
    tracing::debug,
};

/// Whether the API still accepts the token. Being unable to ask is an error, not
/// a "no": treating it as one would start a login that is not needed.
pub async fn is_logged_in(env: Environment) -> Result<bool, ErrorResponse> {
    // Check if token is valid
    let access_token = match get_smb_token(env) {
        Ok(token) => token,
        Err(_) => return Ok(false),
    };
    match me(env, client(), &access_token).await {
        Ok(user) => {
            debug!("Authorized as: {:?}", user.id);
            Ok(true)
        }
        Err(error) if is_unauthorized(&error) => Ok(false),
        Err(error) => Err(error),
    }
}
