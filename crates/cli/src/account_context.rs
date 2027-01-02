//! Which signed-in account this process acts as.
//!
//! Normally that is the active account in `accounts.json`, which every terminal
//! and agent on the computer shares. `--account` or `SMB_ACCOUNT` names another
//! one for this process only. Every token and session lookup goes through
//! [`current`], so naming an account changes all of them together.
//!
//! A named account that is missing is always an error. Falling back to the
//! active one would run the command as somebody the user did not choose.

use {
    crate::{
        account::{migrate::migrate_legacy, switch::find_account},
        accounts::{Account, Accounts},
        deploy::process_deploy_artifact::{env_token, TOKEN_ENV},
    },
    anyhow::{anyhow, Result},
    smbcloud_model::project::Config,
    smbcloud_network::environment::Environment,
    std::{
        future::Future,
        sync::{Arc, Mutex, OnceLock, PoisonError},
    },
};

/// Set once in `main`, like CI mode, so deep code needs no extra parameter.
static NAMED: OnceLock<i32> = OnceLock::new();

/// `smb --mcp` sets this for the commands it runs when nobody chose an account:
/// act as this one, unless another is remembered for the project.
pub const SESSION_ENV: &str = "SMB_SESSION_ACCOUNT";

static SESSION: OnceLock<i32> = OnceLock::new();

/// The account `smb deploy` or `smb migrate` settled on for the project at hand.
static PROJECT: Mutex<Option<i32>> = Mutex::new(None);

/// A tenant and project selection that lives in memory.
pub type Selection = Arc<Mutex<Config>>;

/// What one task acts with, in place of the process-wide choice.
#[derive(Clone)]
pub struct Scope {
    pub account: Option<i32>,
    /// Used instead of the saved selection, and never written back to it.
    pub selection: Option<Selection>,
}

tokio::task_local! {
    static SCOPED: Scope;
}

/// Resolve `name` (an email or a user id) and act as that account from here on.
pub async fn name_account(env: Environment, name: &str) -> Result<()> {
    let id = resolve(env, name).await?;
    NAMED
        .set(id)
        .map_err(|_| anyhow!("The account was already chosen."))
}

pub async fn resolve(env: Environment, name: &str) -> Result<i32> {
    let name = name.trim();
    if name.is_empty() {
        // An empty variable in a script must not mean "the active account".
        return Err(anyhow!(
            "The account name is empty. Name one with --account, or unset SMB_ACCOUNT."
        ));
    }
    migrate_legacy(env).await?;
    if let Ok(id) = name.parse::<i32>() {
        let accounts = Accounts::load(&Accounts::dir(env)?)?;
        return match accounts.accounts.contains_key(&id) {
            true => Ok(id),
            false => Err(anyhow!(
                "No account with id {id} is logged in. See `smb account list`."
            )),
        };
    }
    find_account(env, name).await
}

/// `SMB_TOKEN` and a named account both say who is deploying.
pub fn refuse_deploy_token() -> Result<()> {
    match env_token() {
        Some(_) => Err(anyhow!(
            "{TOKEN_ENV} is set and an account is named too. Unset {TOKEN_ENV}, or leave out \
             --account and SMB_ACCOUNT."
        )),
        None => Ok(()),
    }
}

pub async fn act_in<F: Future>(scope: Scope, future: F) -> F::Output {
    SCOPED.scope(scope, future).await
}

/// The selection of the scope, if it has one of its own.
pub fn selection() -> Option<Selection> {
    SCOPED
        .try_with(|scope| scope.selection.clone())
        .ok()
        .flatten()
}

/// The account named for this process or task, if any.
pub fn named() -> Option<i32> {
    SCOPED
        .try_with(|scope| scope.account)
        .ok()
        .flatten()
        .or_else(|| NAMED.get().copied())
}

pub fn use_for_project(id: Option<i32>) {
    *PROJECT.lock().unwrap_or_else(PoisonError::into_inner) = id;
}

pub fn name_session(id: i32) {
    // Set once, from `main`.
    let _ = SESSION.set(id);
}

/// The account of the MCP session that runs this command, if nobody chose one.
pub fn session() -> Option<i32> {
    SESSION.get().copied()
}

fn acting() -> Option<i32> {
    named()
        .or_else(|| *PROJECT.lock().unwrap_or_else(PoisonError::into_inner))
        .or_else(session)
}

/// The account to act as: the named one, the one for the project, the one of
/// the MCP session, else the active one.
pub fn current(accounts: &Accounts) -> Result<Option<(i32, &Account)>> {
    let Some(id) = acting() else {
        return Ok(accounts.active());
    };
    match accounts.accounts.get(&id) {
        Some(account) => Ok(Some((id, account))),
        None => Err(logged_out()),
    }
}

pub fn current_mut(accounts: &mut Accounts) -> Result<Option<&mut Account>> {
    let Some(id) = acting() else {
        return Ok(accounts.active_mut());
    };
    match accounts.accounts.get_mut(&id) {
        Some(account) => Ok(Some(account)),
        None => Err(logged_out()),
    }
}

fn logged_out() -> anyhow::Error {
    anyhow!("The account this command acts as is no longer logged in. Run `smb login`.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Accounts {
        let mut accounts = Accounts::default();
        accounts.upsert(1, "one@example.com", "t1");
        accounts.upsert(2, "two@example.com", "t2");
        accounts
    }

    async fn act_as<F: Future>(id: i32, future: F) -> F::Output {
        let scope = Scope {
            account: Some(id),
            selection: None,
        };
        act_in(scope, future).await
    }

    fn token(accounts: &Accounts) -> Option<String> {
        current(accounts)
            .unwrap()
            .map(|(_, account)| account.token.clone())
    }

    #[tokio::test]
    async fn a_named_account_wins_over_the_active_one() {
        let accounts = two();
        assert_eq!(token(&accounts).as_deref(), Some("t2"));
        act_as(1, async {
            assert_eq!(token(&accounts).as_deref(), Some("t1"));
        })
        .await;
        assert_eq!(token(&accounts).as_deref(), Some("t2"));
    }

    #[tokio::test]
    async fn a_missing_named_account_never_falls_back() {
        let mut accounts = two();
        act_as(9, async {
            assert!(current(&accounts).is_err());
            assert!(current_mut(&mut accounts).is_err());
        })
        .await;
    }

    #[tokio::test]
    async fn an_empty_name_is_an_error() {
        assert!(resolve(Environment::Dev, " ").await.is_err());
    }
}
