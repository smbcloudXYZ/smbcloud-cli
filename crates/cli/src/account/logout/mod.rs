use {
    crate::{
        account::switch::find_account,
        accounts::Accounts,
        cli::CommandResult,
        client,
        token::smb_token_file_path::smb_token_file_path,
        ui::{fail_message, fail_symbol, highlight, prompt, succeed_message, succeed_symbol},
    },
    anyhow::{anyhow, Result},
    log::debug,
    smbcloud_auth::logout::logout,
    smbcloud_model::error_codes::{ErrorCode, ErrorResponse},
    smbcloud_network::environment::Environment,
    spinners::Spinner,
    std::fs,
};

/// Log out of `user` (an email), or of the active account.
pub async fn process_logout(env: Environment, user: Option<String>) -> Result<CommandResult> {
    crate::account::migrate::migrate_legacy(env).await?;
    let dir = Accounts::dir(env)?;
    let accounts = Accounts::load(&dir)?;

    let id = match &user {
        Some(email) => Some(find_account(env, email).await?),
        None => accounts.active().map(|(id, _)| id),
    };

    let Some(id) = id else {
        // Nothing stored. A legacy file that could not be migrated (offline,
        // expired) still counts as a login to remove.
        return match smb_token_file_path(env) {
            Some(path) => {
                fs::remove_file(path)?;
                Ok(done("You are logged out!"))
            }
            None => Ok(CommandResult {
                spinner: Spinner::new(
                    spinners::Spinners::SimpleDotsScrolling,
                    succeed_message("Loading"),
                ),
                symbol: fail_symbol(),
                msg: fail_message("You are not logged in. Please login first."),
            }),
        };
    };

    let account = Accounts::load(&dir)?
        .accounts
        .remove(&id)
        .ok_or_else(|| anyhow!("That account is no longer logged in."))?;
    // In --ci mode this defaults to "yes": running `smb --ci logout` is an
    // explicit request, so proceed without prompting.
    let confirm = prompt::confirm(&format!("Log out of {}? y/n", account.email), true)?;
    if !confirm {
        return Ok(done("Cancelled."));
    }

    let spinner = Spinner::new(
        spinners::Spinners::SimpleDotsScrolling,
        succeed_message("Logging you out"),
    );
    // An expired token or no network must not block removing the account
    // locally, but a token the server still honours deserves a warning.
    // `logout` reports a failed request (no network) as `Unknown` and any
    // answer from the server, an expired session included, as `Unauthorized`.
    let reached_server = match logout(env, client(), account.token.clone()).await {
        Ok(_) => true,
        Err(ErrorResponse::Error {
            error_code: ErrorCode::Unknown,
            message,
        }) => {
            debug!("Could not reach the server to sign out: {message}");
            false
        }
        Err(_) => true,
    };

    // The account that takes over, if the one leaving was active.
    let next = Accounts::update(&dir, |accounts| {
        let was_active = accounts.active == Some(id);
        accounts.remove(id);
        Ok(accounts
            .active()
            .filter(|_| was_active)
            .map(|(_, account)| account.email.clone()))
    })?;
    if let Some(path) = smb_token_file_path(env) {
        fs::remove_file(path)?;
    }

    let mut msg = match next {
        Some(next) => format!(
            "Logged out {}. Switched to {}.",
            highlight(&account.email),
            highlight(&next)
        ),
        None => format!("Logged out {}.", highlight(&account.email)),
    };
    if !reached_server {
        msg.push_str(
            " Could not reach the server, so the token stays valid there until it expires.",
        );
    }
    Ok(CommandResult {
        spinner,
        symbol: succeed_symbol(),
        msg: succeed_message(&msg),
    })
}

fn done(message: &str) -> CommandResult {
    CommandResult {
        spinner: Spinner::new(
            spinners::Spinners::SimpleDotsScrolling,
            succeed_message("Loading"),
        ),
        symbol: succeed_symbol(),
        msg: succeed_message(message),
    }
}
