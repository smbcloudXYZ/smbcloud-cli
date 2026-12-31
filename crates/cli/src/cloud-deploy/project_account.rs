//! Which signed-in account deploys or migrates a project.
//!
//! When nobody named one, the account remembered for the project is used.
//! Failing that, the current account is, unless it cannot see the project and
//! another signed-in one can. Then the user is asked, and never silently moved.

use {
    crate::{
        account::session::is_unauthorized, account_context, accounts::Accounts, ci::is_ci, client,
        project_accounts::ProjectAccounts,
    },
    anyhow::{anyhow, Result},
    dialoguer::{theme::ColorfulTheme, Confirm, Select},
    smbcloud_auth::me::me,
    smbcloud_model::error_codes::{ErrorCode, ErrorResponse},
    smbcloud_network::environment::Environment,
    smbcloud_networking::smb_client::SmbClient,
    smbcloud_networking_project::crud_project_read::get_project,
    std::io::IsTerminal,
};

/// Act as the account for `project` from here to the end of the command, or
/// until this is called again.
pub(crate) async fn use_project_account(env: Environment, project: i32) -> Result<()> {
    account_context::use_for_project(None);
    if account_context::named().is_some() {
        return Ok(());
    }
    let dir = Accounts::dir(env)?;
    let accounts = Accounts::load(&dir)?;
    // With only a token file from before multiple accounts there is no choice.
    let Some((current, account)) = account_context::current(&accounts)? else {
        return Ok(());
    };

    if let Some(id) = ProjectAccounts::load(&dir)?.get(project) {
        let forget = format!("`smb account projects --forget {project}`");
        let Some(remembered) = accounts.accounts.get(&id) else {
            return Err(anyhow!(
                "The account remembered for project {project} is no longer logged in. \
                 Run `smb login`, or {forget}."
            ));
        };
        if !can_see(env, &remembered.token, project).await? {
            return Err(anyhow!(
                "{} is remembered for project {project} but cannot open it. Run `smb login` \
                 if its session expired, or {forget}.",
                remembered.email
            ));
        }
        if id != current {
            act_for(id, &remembered.email, project);
        }
        return Ok(());
    }

    if can_see(env, &account.token, project).await? {
        return Ok(());
    }
    // The API gives the same answer for an expired session, which is no reason
    // to move to another account.
    match me(env, client(), &account.token).await {
        Ok(_) => {}
        Err(error) if is_unauthorized(&error) => {
            return Err(anyhow!(
                "The session of {} has expired. Run `smb login` to renew it.",
                account.email
            ))
        }
        Err(error) => return Err(error.into()),
    }

    let mut others = Vec::new();
    for (id, other) in &accounts.accounts {
        if *id != current && can_see(env, &other.token, project).await? {
            others.push((*id, other.email.as_str()));
        }
    }
    // Nobody here can see it: the project check that follows says so.
    if others.is_empty() {
        return Ok(());
    }

    let emails: Vec<&str> = others.iter().map(|(_, email)| *email).collect();
    if is_ci() || !std::io::stdin().is_terminal() {
        return Err(anyhow!(stopped(
            project,
            &account.email,
            &emails,
            account_context::session().is_some()
        )));
    }
    let Some((id, email)) = ask(project, &account.email, &emails)?.and_then(|i| others.get(i))
    else {
        return Err(anyhow!(
            "Stopped. Name the account to use with --account <email>."
        ));
    };
    ProjectAccounts::remember(&dir, project, *id)?;
    act_for(*id, email, project);
    Ok(())
}

fn act_for(id: i32, email: &str, project: i32) {
    eprintln!("Acting as {email} for project {project}.");
    account_context::use_for_project(Some(id));
}

/// A refusal means no. Anything else (no network, a server error) says nothing
/// about who may open the project, so it stops the search.
async fn can_see(env: Environment, token: &str, project: i32) -> Result<bool> {
    let read = get_project(
        env,
        (&SmbClient::Cli, ""),
        token.to_string(),
        project.to_string(),
    )
    .await;
    match read {
        Ok(_) => Ok(true),
        Err(error) if is_refusal(&error) => Ok(false),
        Err(error) => Err(anyhow!(
            "Could not check who can open project {project}: {error}"
        )),
    }
}

fn is_refusal(error: &ErrorResponse) -> bool {
    let ErrorResponse::Error { error_code, .. } = error;
    matches!(
        error_code,
        ErrorCode::Unauthorized | ErrorCode::ProjectNotFound
    )
}

/// The position in `others` the user agreed to, if any.
fn ask(project: i32, current: &str, others: &[&str]) -> Result<Option<usize>> {
    println!("{current} cannot open project {project}.");
    if let [only] = others {
        let yes = Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt(format!(
                "Use {only} for it, and remember that on this computer?"
            ))
            .default(false)
            .interact()?;
        return Ok(yes.then_some(0));
    }
    let mut items = others.to_vec();
    items.push("None of these");
    let picked = Select::with_theme(&ColorfulTheme::default())
        .with_prompt("Use which account for it? It is remembered on this computer")
        .items(&items)
        .default(others.len())
        .interact()?;
    Ok((picked < others.len()).then_some(picked))
}

/// What to say when there is nobody to ask.
fn stopped(project: i32, current: &str, others: &[&str], from_mcp: bool) -> String {
    let how = if from_mcp {
        format!(
            "Call account_use with {}, then try again.",
            others.join(" or ")
        )
    } else {
        let flags: Vec<String> = others.iter().map(|o| format!("--account {o}")).collect();
        format!("Add {} to the command.", flags.join(" or "))
    };
    format!("{current} cannot open project {project}. {how}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terminal_is_told_the_flag_and_mcp_the_tool() {
        assert_eq!(
            stopped(7, "one@example.com", &["two@example.com"], false),
            "one@example.com cannot open project 7. Add --account two@example.com to the command."
        );
        assert_eq!(
            stopped(
                7,
                "one@example.com",
                &["a@example.com", "b@example.com"],
                true
            ),
            "one@example.com cannot open project 7. Call account_use with a@example.com or \
             b@example.com, then try again."
        );
    }

    #[test]
    fn only_a_refusal_counts_as_no_access() {
        let error = |error_code| ErrorResponse::Error {
            error_code,
            message: String::new(),
        };
        assert!(is_refusal(&error(ErrorCode::Unauthorized)));
        assert!(is_refusal(&error(ErrorCode::ProjectNotFound)));
        assert!(!is_refusal(&error(ErrorCode::NetworkError)));
    }
}
