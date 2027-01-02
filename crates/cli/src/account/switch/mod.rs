//! `smb switch` and `smb account list`: choose between signed-in accounts.

use {
    crate::{
        account::migrate::migrate_legacy,
        accounts::{Accounts, Next},
        cli::CommandResult,
        client,
        ui::{fail_message, fail_symbol, highlight, prompt, succeed_message, succeed_symbol},
    },
    anyhow::{anyhow, Result},
    smbcloud_auth::me::me,
    smbcloud_network::environment::Environment,
    spinners::Spinner,
    std::path::Path,
};

/// Find an account by email. A miss refreshes every stored email first, since
/// the account may have changed it since it was last seen.
pub async fn find_account(env: Environment, email: &str) -> Result<i32> {
    let dir = Accounts::dir(env)?;
    let accounts = Accounts::load(&dir)?;
    if let Some(id) = accounts.find_by_email(email) {
        return Ok(id);
    }
    let accounts = refresh_emails(env, &dir, accounts).await?;
    accounts.find_by_email(email).ok_or_else(|| {
        let signed_in = accounts.emails().join(", ");
        if signed_in.is_empty() {
            anyhow!("You are not logged in. Run `smb login` first.")
        } else {
            anyhow!("No account {email}. Logged in: {signed_in}. Run `smb login` to add it.")
        }
    })
}

/// Ask the API who each token belongs to and correct the stored label.
async fn refresh_emails(env: Environment, dir: &Path, accounts: Accounts) -> Result<Accounts> {
    let mut emails = Vec::new();
    for (id, account) in &accounts.accounts {
        if let Ok(user) = me(env, client(), &account.token).await {
            if user.email != account.email {
                emails.push((*id, user.email));
            }
        }
    }
    if emails.is_empty() {
        return Ok(accounts);
    }
    relabel(dir, &emails)
}

fn relabel(dir: &Path, emails: &[(i32, String)]) -> Result<Accounts> {
    Accounts::update(dir, |accounts| {
        for (id, email) in emails {
            accounts.relabel(*id, email);
        }
        Ok(accounts.clone())
    })
}

pub async fn process_switch(env: Environment, email: Option<String>) -> Result<CommandResult> {
    migrate_legacy(env).await?;
    let dir = Accounts::dir(env)?;
    let accounts = Accounts::load(&dir)?;

    let id = match email {
        Some(email) => find_account(env, &email).await?,
        None => match accounts.next()? {
            Next::Toggle(id) => id,
            Next::Prompt => {
                let ids: Vec<i32> = accounts.accounts.keys().copied().collect();
                let labels: Vec<String> = ids
                    .iter()
                    .map(|id| {
                        let email = &accounts.accounts[id].email;
                        if accounts.active == Some(*id) {
                            format!("{email} (active)")
                        } else {
                            email.clone()
                        }
                    })
                    .collect();
                let default = ids.iter().position(|id| accounts.active == Some(*id));
                ids[prompt::select(
                    "Switch to which account?",
                    &labels,
                    default.unwrap_or(0),
                    None,
                )?]
            }
        },
    };

    let email = Accounts::update(&dir, |accounts| {
        accounts.set_active(id)?;
        Ok(accounts.accounts[&id].email.clone())
    })?;

    let mut msg = format!("Switched to {}.", highlight(&email));
    if std::env::var("SMB_TOKEN").is_ok_and(|token| !token.trim().is_empty()) {
        msg.push_str(" SMB_TOKEN is set and still overrides the active account for deploys.");
    }
    Ok(CommandResult {
        spinner: Spinner::new(
            spinners::Spinners::SimpleDotsScrolling,
            succeed_message("Loading"),
        ),
        symbol: succeed_symbol(),
        msg: succeed_message(&msg),
    })
}

pub async fn process_list(env: Environment) -> Result<CommandResult> {
    migrate_legacy(env).await?;
    let dir = Accounts::dir(env)?;
    let accounts = Accounts::load(&dir)?;

    if accounts.is_empty() {
        return Ok(CommandResult {
            spinner: Spinner::new(
                spinners::Spinners::SimpleDotsScrolling,
                succeed_message("Loading"),
            ),
            symbol: fail_symbol(),
            msg: fail_message("You are not logged in. Run `smb login`."),
        });
    }

    let snapshot: Vec<(i32, String, String)> = accounts
        .accounts
        .iter()
        .map(|(id, a)| (*id, a.email.clone(), a.token.clone()))
        .collect();
    let mut relabelled = Vec::new();
    for (id, stored_email, token) in snapshot {
        let (email, valid) = match me(env, client(), &token).await {
            Ok(user) => (user.email, true),
            Err(_) => (stored_email.clone(), false),
        };
        if valid && email != stored_email {
            relabelled.push((id, email.clone()));
        }
        let active = accounts.active == Some(id);
        let mark = if active { "✓" } else { "-" };
        let suffix = if active { " (active)" } else { "" };
        let state = if valid {
            String::new()
        } else {
            format!(" (session expired, run `smb logout --user {email}` and login again)")
        };
        println!("{mark} {}{suffix}{state}", highlight(&email));
    }
    if !relabelled.is_empty() {
        relabel(&dir, &relabelled)?;
    }

    Ok(CommandResult {
        spinner: Spinner::new(
            spinners::Spinners::SimpleDotsScrolling,
            succeed_message("Loading"),
        ),
        symbol: succeed_symbol(),
        msg: succeed_message("Done."),
    })
}
