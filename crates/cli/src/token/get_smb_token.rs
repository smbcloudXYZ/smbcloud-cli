use {
    crate::{account_context, accounts::Accounts, token::smb_token_file_path::smb_token_file_path},
    anyhow::{anyhow, Result},
    log::debug,
    smbcloud_network::environment::Environment,
};

/// The token to use: the named or active account's, else the pre-multi-account
/// `token` file. An unreadable `accounts.json` is an error, because that file may
/// hold someone else's login.
pub fn get_smb_token(env: Environment) -> Result<String> {
    let accounts = Accounts::load(&Accounts::dir(env)?)?;
    if let Some((_, account)) = account_context::current(&accounts)? {
        if account.token.is_empty() {
            return Err(anyhow!(
                "The login of {} has no token. Run `smb login` to renew it.",
                account.email
            ));
        }
        return Ok(account.token.clone());
    }
    if smb_token_file_path(env).is_none() && !accounts.is_empty() {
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
