//! What one MCP server process remembers: the account it acts as, and the
//! tenant and project selected in it.
//!
//! None of it is written back, so two agents on one computer, or an agent and a
//! terminal, cannot redirect each other.

use {
    crate::{
        account_context::{Scope, Selection},
        accounts::Accounts,
        session_config,
    },
    anyhow::{anyhow, Result},
    serde::Serialize,
    smbcloud_model::project::Config,
    smbcloud_network::environment::Environment,
    std::{
        collections::HashMap,
        sync::{Arc, Mutex, MutexGuard, PoisonError},
    },
};

pub struct McpSession {
    /// Started with `--account` or `SMB_ACCOUNT`: the account never changes.
    locked: bool,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// `None` until somebody is logged in, or with only a legacy token file.
    account: Option<i32>,
    chosen: bool,
    /// Kept per account, so changing account and back restores the selection.
    selections: HashMap<Option<i32>, Selection>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct AccountEntry {
    pub id: i32,
    pub email: String,
    pub in_use: bool,
}

#[derive(Debug, Serialize)]
pub struct AccountList {
    pub accounts: Vec<AccountEntry>,
    /// Whether `account_use` is refused in this session.
    pub locked: bool,
}

impl McpSession {
    pub fn new(named: Option<i32>) -> Self {
        Self {
            locked: named.is_some(),
            state: Mutex::new(State {
                account: named,
                chosen: named.is_some(),
                ..State::default()
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The account and selection for one tool call. The call keeps them to the
    /// end, even if `account_use` runs meanwhile.
    pub fn scope(&self, env: Environment) -> Result<Scope> {
        let accounts = Accounts::load(&Accounts::dir(env)?)?;
        self.scope_for(&accounts, || session_config::read_legacy(env))
    }

    fn scope_for(
        &self,
        accounts: &Accounts,
        legacy: impl FnOnce() -> Result<Config>,
    ) -> Result<Scope> {
        let mut state = self.state();
        // Fixed the first time there is one, so `smb switch` elsewhere does not
        // move a running session to another account.
        let account = state.account.or(accounts.active().map(|(id, _)| id));
        state.account = account;

        let selection = match state.selections.get(&account) {
            Some(selection) => selection.clone(),
            None => {
                let saved = match account {
                    Some(id) => accounts.accounts.get(&id).map(|a| a.session.clone()),
                    None => Some(legacy()?),
                };
                let found = saved.is_some();
                let selection = Selection::new(Mutex::new(saved.unwrap_or_default()));
                // A logged-out account may come back with its saved selection.
                if found {
                    state.selections.insert(account, Arc::clone(&selection));
                }
                selection
            }
        };
        Ok(Scope {
            account,
            selection: Some(selection),
        })
    }

    pub fn check_unlocked(&self) -> Result<()> {
        if self.locked {
            return Err(anyhow!(
                "This session is locked to the account it was started with (--account or \
                 SMB_ACCOUNT). To use another one, change how the server is started."
            ));
        }
        Ok(())
    }

    pub fn use_account(&self, id: i32) -> Result<()> {
        self.check_unlocked()?;
        let mut state = self.state();
        state.account = Some(id);
        state.chosen = true;
        Ok(())
    }

    /// Whether the account was picked for this session, and not just the active
    /// one when it started.
    pub fn chosen(&self) -> bool {
        self.state().chosen
    }

    /// The accounts this session may act as. A locked session is told of no others.
    pub fn list(&self, accounts: &Accounts) -> AccountList {
        let in_use = self.state().account;
        let accounts = accounts
            .accounts
            .iter()
            .map(|(id, account)| AccountEntry {
                id: *id,
                email: account.email.clone(),
                in_use: Some(*id) == in_use,
            })
            .filter(|entry| entry.in_use || !self.locked)
            .collect();
        AccountList {
            accounts,
            locked: self.locked,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smbcloud_model::project::Project;

    fn two() -> Accounts {
        let mut accounts = Accounts::default();
        accounts.upsert(1, "one@example.com", "t1");
        accounts.upsert(2, "two@example.com", "t2");
        accounts
    }

    fn scope(session: &McpSession, accounts: &Accounts) -> Scope {
        session
            .scope_for(accounts, || Ok(Config::default()))
            .unwrap()
    }

    fn select(scope: &Scope, id: i32) {
        let project: Project =
            serde_json::from_value(serde_json::json!({ "id": id })).expect("a project");
        scope
            .selection
            .as_ref()
            .unwrap()
            .lock()
            .unwrap()
            .current_project = Some(project);
    }

    fn selected(scope: &Scope) -> Option<i32> {
        let selection = scope.selection.as_ref().unwrap().lock().unwrap();
        selection.current_project.as_ref().map(|p| p.id)
    }

    #[test]
    fn switching_elsewhere_does_not_move_a_session() {
        let mut accounts = two();
        let session = McpSession::new(None);
        assert_eq!(scope(&session, &accounts).account, Some(2));
        accounts.set_active(1).unwrap();
        assert_eq!(scope(&session, &accounts).account, Some(2));
        assert!(!session.chosen());
    }

    #[test]
    fn a_session_started_before_login_takes_the_first_account() {
        let session = McpSession::new(None);
        assert_eq!(scope(&session, &Accounts::default()).account, None);
        assert_eq!(scope(&session, &two()).account, Some(2));
    }

    #[test]
    fn a_running_call_keeps_its_account() {
        let accounts = two();
        let session = McpSession::new(None);
        let running = scope(&session, &accounts);
        session.use_account(1).unwrap();
        assert_eq!(running.account, Some(2));
        assert_eq!(scope(&session, &accounts).account, Some(1));
        assert!(session.chosen());
    }

    #[test]
    fn selections_stay_in_their_session_and_account() {
        let accounts = two();
        let (first, second) = (McpSession::new(None), McpSession::new(None));
        select(&scope(&first, &accounts), 7);
        assert_eq!(selected(&scope(&first, &accounts)), Some(7));
        assert_eq!(selected(&scope(&second, &accounts)), None);
        first.use_account(1).unwrap();
        assert_eq!(selected(&scope(&first, &accounts)), None);
        first.use_account(2).unwrap();
        assert_eq!(selected(&scope(&first, &accounts)), Some(7));
    }

    #[test]
    fn a_locked_session_shows_and_uses_one_account() {
        let session = McpSession::new(Some(1));
        assert!(session.use_account(2).is_err());
        assert_eq!(scope(&session, &two()).account, Some(1));
        let list = session.list(&two());
        assert!(list.locked);
        assert_eq!(
            list.accounts,
            [AccountEntry {
                id: 1,
                email: "one@example.com".to_string(),
                in_use: true
            }]
        );
    }

    #[test]
    fn a_list_never_holds_a_token() {
        let session = McpSession::new(None);
        scope(&session, &two());
        let list = serde_json::to_string(&session.list(&two())).unwrap();
        assert!(list.contains("one@example.com") && list.contains("two@example.com"));
        assert!(!list.contains("t1") && !list.contains("t2"), "{list}");
    }
}
