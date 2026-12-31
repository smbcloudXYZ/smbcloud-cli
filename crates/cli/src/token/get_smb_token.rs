use {
    crate::{accounts::Accounts, token::smb_token_file_path::smb_token_file_path},
    anyhow::{anyhow, Result},
    log::debug,
    smbcloud_network::environment::Environment,
};

/// The token to use: the active account's, else the pre-multi-account `token`
/// file.
pub fn get_smb_token(env: Environment) -> Result<String> {
    if let Some(token) = active_account_token(env) {
        return Ok(token);
    }
    if smb_token_file_path(env).is_none() && !Accounts::load(&Accounts::dir(env)?)?.is_empty() {
        return Err(anyhow!(
            "No account is active. Run `smb switch <email>` to pick one."
        ));
    }
    if let Some(path) = smb_token_file_path(env) {
        std::fs::read_to_string(path).map_err(|e| {
            debug!("Error while reading token: {}", e);
            anyhow!("Error while reading token. Are you logged in?")
        })
    } else {
        Err(anyhow!("You are not logged in. Run `smb login` first."))
    }
}

fn active_account_token(env: Environment) -> Option<String> {
    let dir = Accounts::dir(env).ok()?;
    let accounts = Accounts::load(&dir).ok()?;
    accounts
        .active()
        .map(|(_, account)| account.token.clone())
        .filter(|token| !token.is_empty())
}
