//! Moves a pre-multi-account login into `accounts.json`.

use {
    crate::{
        accounts::Accounts, client, session_config, token::smb_token_file_path::smb_token_file_path,
    },
    anyhow::Result,
    smbcloud_auth::me::me,
    smbcloud_network::environment::Environment,
    std::fs,
};

/// Move the legacy `token` file (and the global `config.toml` selection) into
/// `accounts.json`. Best effort: a token that no longer works, or no network,
/// leaves the file where it is, and it keeps being read as before.
///
/// The file holds the most recent sign-in, so it becomes the active account.
pub async fn migrate_legacy(env: Environment) -> Result<()> {
    let Some(path) = smb_token_file_path(env) else {
        return Ok(());
    };
    let Ok(token) = fs::read_to_string(&path) else {
        return Ok(());
    };
    let token = token.trim().to_string();
    if token.is_empty() {
        return Ok(());
    }
    let Ok(user) = me(env, client(), &token).await else {
        return Ok(());
    };

    // Read the global selection before the account takes over `read`.
    let legacy_session = session_config::read_legacy(env).unwrap_or_default();

    let dir = Accounts::dir(env)?;
    Accounts::update(&dir, |accounts| {
        let is_new = !accounts.accounts.contains_key(&user.id);
        accounts.upsert(user.id, &user.email, &token);
        if is_new {
            if let Some(account) = accounts.active_mut() {
                account.session = legacy_session;
            }
        }
        Ok(())
    })?;
    fs::remove_file(path)?;
    Ok(())
}
