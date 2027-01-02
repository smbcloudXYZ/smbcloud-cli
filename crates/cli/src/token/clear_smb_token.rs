use {
    crate::{account_context, accounts::Accounts, token::smb_token_file_path::smb_token_file_path},
    anyhow::Result,
    smbcloud_network::environment::Environment,
    std::fs,
};

/// Forget the credentials in use: the account acted as or, with no accounts
/// stored, the legacy token file. Other accounts stay signed in, but none takes
/// over: whoever signs out must not carry on as somebody else.
pub fn clear_smb_token(env: Environment) -> Result<()> {
    let dir = Accounts::dir(env)?;
    Accounts::update(&dir, |accounts| {
        if let Some((id, _)) = account_context::current(accounts)? {
            accounts.accounts.remove(&id);
            if accounts.active == Some(id) {
                accounts.active = None;
            }
        }
        Ok(())
    })?;
    if let Some(path) = smb_token_file_path(env) {
        fs::remove_file(path)?;
    }
    Ok(())
}
