use {
    crate::{
        account::switch::find_account,
        accounts::Accounts,
        cli::CommandResult,
        client,
        token::smb_token_file_path::smb_token_file_path,
        ui::{fail_message, fail_symbol, highlight, prompt, succeed_message, succeed_symbol},
    },
    anyhow::Result,
    log::debug,
    smbcloud_auth::logout::logout,
    smbcloud_network::environment::Environment,
    spinners::Spinner,
    std::fs,
};

/// Log out of `user` (an email), or of the active account.
pub async fn process_logout(env: Environment, user: Option<String>) -> Result<CommandResult> {
    crate::account::migrate::migrate_legacy(env).await?;
    let dir = Accounts::dir(env)?;
    let mut accounts = Accounts::load(&dir)?;

    let id = match &user {
        Some(email) => Some(find_account(env, &mut accounts, email).await?),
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

    let account = accounts.accounts[&id].clone();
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
    let revoked = match logout(env, client(), account.token.clone()).await {
        Ok(_) => true,
        // A 401 means the session is already gone on the server.
        Err(e) if e.to_string().contains("Unauthorized") => true,
        Err(e) => {
            debug!("Server sign-out failed: {e}");
            false
        }
    };

    let was_active = accounts.active == Some(id);
    let next = accounts.remove(id);
    accounts.save(&dir)?;
    if let Some(path) = smb_token_file_path(env) {
        fs::remove_file(path)?;
    }

    let mut msg = match next.filter(|_| was_active) {
        Some(next) => format!(
            "Logged out {}. Switched to {}.",
            highlight(&account.email),
            highlight(&accounts.accounts[&next].email)
        ),
        None => format!("Logged out {}.", highlight(&account.email)),
    };
    if !revoked {
        msg.push_str(
            " The server could not be reached, so the token stays valid there until it expires.",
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
