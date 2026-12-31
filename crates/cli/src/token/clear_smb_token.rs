use {
    crate::{accounts::Accounts, token::smb_token_file_path::smb_token_file_path},
    anyhow::Result,
    smbcloud_network::environment::Environment,
    std::fs,
};

/// Forget the credentials in use: the active account (the next one, if any,
/// takes over) or, with no accounts stored, the legacy token file. Other
/// accounts stay signed in.
pub fn clear_smb_token(env: Environment) -> Result<()> {
    let dir = Accounts::dir(env)?;
    Accounts::update(&dir, |accounts| {
        if let Some((id, _)) = accounts.active() {
            accounts.remove(id);
        }
        Ok(())
    })?;
    if let Some(path) = smb_token_file_path(env) {
        fs::remove_file(path)?;
    }
    Ok(())
}
