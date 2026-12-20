//! The accounts `smb` is signed in to, kept in `accounts.json`.
//!
//! Modelled on `gh`'s `hosts.yml`: one file per environment (`~/.smb`,
//! `~/.smb-dev`) naming the active account and holding every signed-in
//! account's token. Accounts are keyed by the immutable user id; the email is
//! only a label, refreshed whenever the API reports it. Each account also owns
//! its session (the tenant and project picked with `smb tenant use` and
//! `smb project use`), so switching accounts never carries one account's
//! selection over to another.
//!
//! A bare `token` file from before multi-account support is still read until
//! the next account command migrates it (see [`crate::account::migrate`]).

use {
    anyhow::{anyhow, Context, Result},
    serde::{Deserialize, Serialize},
    smbcloud_model::project::Config,
    smbcloud_network::environment::Environment,
    std::{
        collections::BTreeMap,
        fs,
        path::{Path, PathBuf},
    },
};

const FILE_NAME: &str = "accounts.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub email: String,
    /// The stored `Authorization` value, exactly as the API issued it.
    pub token: String,
    /// The tenant/project selected while this account was active.
    #[serde(default)]
    pub session: Config,
}

/// What `switch` should do when no account is named.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// Exactly two accounts: the one that is not active.
    Toggle(i32),
    /// More than two: ask.
    Prompt,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Accounts {
    /// The id of the active account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<i32>,
    #[serde(default)]
    pub accounts: BTreeMap<i32, Account>,
}

impl Accounts {
    pub fn dir(env: Environment) -> Result<PathBuf> {
        let home =
            home::home_dir().ok_or_else(|| anyhow!("Failed to resolve your home directory."))?;
        Ok(home.join(env.smb_dir()))
    }

    pub fn path(dir: &Path) -> PathBuf {
        dir.join(FILE_NAME)
    }

    /// A missing file is no accounts; an unreadable one is an error rather
    /// than a silent reset, since saving over it would lose every token.
    pub fn load(dir: &Path) -> Result<Self> {
        let path = Self::path(dir);
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .with_context(|| format!("{} is not valid JSON.", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("Could not read {}.", path.display())),
        }
    }

    /// Write atomically and owner-only.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).with_context(|| format!("Could not create {}.", dir.display()))?;
        let path = Self::path(dir);
        let tmp = dir.join(format!("{FILE_NAME}.tmp"));
        fs::write(&tmp, serde_json::to_string_pretty(self)?)
            .with_context(|| format!("Could not write {}.", tmp.display()))?;
        restrict_permissions(&tmp)?;
        fs::rename(&tmp, &path).with_context(|| format!("Could not write {}.", path.display()))
    }

    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }

    pub fn active(&self) -> Option<(i32, &Account)> {
        let id = self.active?;
        self.accounts.get(&id).map(|account| (id, account))
    }

    pub fn active_mut(&mut self) -> Option<&mut Account> {
        let id = self.active?;
        self.accounts.get_mut(&id)
    }

    /// Add or replace an account's credentials and make it the active one.
    /// A returning account keeps the session it had.
    pub fn upsert(&mut self, id: i32, email: &str, token: &str) {
        let session = self
            .accounts
            .remove(&id)
            .map(|account| account.session)
            .unwrap_or_default();
        self.accounts.insert(
            id,
            Account {
                email: email.to_string(),
                token: token.trim().to_string(),
                session,
            },
        );
        self.active = Some(id);
    }

    pub fn set_active(&mut self, id: i32) -> Result<()> {
        if self.accounts.contains_key(&id) {
            self.active = Some(id);
            Ok(())
        } else {
            Err(anyhow!("No such account."))
        }
    }

    /// Update an account's email label, e.g. after the user changed it.
    pub fn relabel(&mut self, id: i32, email: &str) {
        if let Some(account) = self.accounts.get_mut(&id) {
            account.email = email.to_string();
        }
    }

    /// Remove an account. If it was the active one, the first remaining
    /// account by email takes over. Returns the new active account.
    pub fn remove(&mut self, id: i32) -> Option<i32> {
        self.accounts.remove(&id);
        if self.active == Some(id) || self.active().is_none() {
            self.active = self
                .accounts
                .iter()
                .min_by_key(|(_, account)| account.email.to_lowercase())
                .map(|(id, _)| *id);
        }
        self.active
    }

    /// Case-insensitive, like email addresses in practice.
    pub fn find_by_email(&self, email: &str) -> Option<i32> {
        self.accounts
            .iter()
            .find(|(_, account)| account.email.eq_ignore_ascii_case(email.trim()))
            .map(|(id, _)| *id)
    }

    pub fn emails(&self) -> Vec<&str> {
        let mut emails: Vec<&str> = self.accounts.values().map(|a| a.email.as_str()).collect();
        emails.sort_by_key(|email| email.to_lowercase());
        emails
    }

    pub fn next(&self) -> Result<Next> {
        match self.accounts.len() {
            0 => Err(anyhow!("You are not logged in. Run `smb login` first.")),
            1 => Err(anyhow!(
                "Only one account is logged in. Run `smb login` to add another."
            )),
            2 => {
                let other = self.accounts.keys().find(|id| Some(**id) != self.active);
                Ok(Next::Toggle(*other.expect("two accounts, one active")))
            }
            _ => Ok(Next::Prompt),
        }
    }
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .with_context(|| format!("Could not set permissions on {}.", path.display()))
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) -> Result<()> {
    // Windows inherits the user-profile ACL, which is already owner-only.
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use smbcloud_model::tenant::{Tenant, TenantKind, TenantRole};

    fn tenant(id: i64) -> Tenant {
        Tenant {
            id,
            name: "Acme".to_string(),
            slug: "acme".to_string(),
            kind: TenantKind::Organization,
            role: TenantRole::Owner,
            projects_count: 1,
            default_project: None,
            current: false,
            internal: false,
            incubated_services: Vec::new(),
            created_at: chrono::Utc::now(),
        }
    }

    fn two() -> Accounts {
        let mut accounts = Accounts::default();
        accounts.upsert(1, "alice@example.com", "ta");
        accounts.upsert(2, "Bob@example.com", "tb");
        accounts
    }

    #[test]
    fn the_last_account_added_is_active() {
        assert_eq!(two().active().unwrap().1.email, "Bob@example.com");
    }

    #[test]
    fn set_active_switches_the_token() {
        let mut accounts = two();
        accounts.set_active(1).unwrap();
        assert_eq!(accounts.active().unwrap().1.token, "ta");
        assert!(accounts.set_active(9).is_err());
    }

    #[test]
    fn a_returning_account_keeps_its_session_and_gets_the_new_token() {
        let mut accounts = two();
        accounts.accounts.get_mut(&1).unwrap().session = Config {
            current_tenant: Some(tenant(7)),
            ..Default::default()
        };
        accounts.upsert(1, "alice2@example.com", "ta2");
        assert_eq!(
            accounts.accounts[&1]
                .session
                .current_tenant
                .as_ref()
                .map(|t| t.id),
            Some(7)
        );
        assert!(accounts.accounts[&2].session.current_tenant.is_none());
        assert_eq!(accounts.accounts.len(), 2);
        assert_eq!(accounts.accounts[&1].email, "alice2@example.com");
        assert_eq!(accounts.accounts[&1].token, "ta2");
        accounts.relabel(2, "bobby@example.com");
        assert_eq!(accounts.find_by_email("BOBBY@example.com"), Some(2));
    }

    #[test]
    fn removing_the_active_account_activates_another() {
        let mut accounts = two();
        assert_eq!(accounts.remove(2), Some(1));
        assert_eq!(accounts.active().unwrap().1.email, "alice@example.com");
        assert_eq!(accounts.remove(1), None);
        assert!(accounts.active.is_none());
    }

    #[test]
    fn removing_an_inactive_account_keeps_the_active_one() {
        let mut accounts = two();
        assert_eq!(accounts.remove(1), Some(2));
    }

    #[test]
    fn emails_match_case_insensitively() {
        assert_eq!(two().find_by_email("bob@example.com"), Some(2));
        assert_eq!(two().find_by_email("nobody@example.com"), None);
    }

    #[test]
    fn next_toggles_with_two_and_errors_with_fewer() {
        let mut accounts = two();
        assert_eq!(accounts.next().unwrap(), Next::Toggle(1));
        accounts.set_active(1).unwrap();
        assert_eq!(accounts.next().unwrap(), Next::Toggle(2));
        assert!(Accounts::default().next().is_err());
        accounts.remove(2);
        assert!(accounts.next().is_err());
        accounts.upsert(2, "bob@example.com", "tb");
        accounts.upsert(3, "carol@example.com", "tc");
        assert_eq!(accounts.next().unwrap(), Next::Prompt);
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let accounts = two();
        accounts.save(dir.path()).unwrap();
        let loaded = Accounts::load(dir.path()).unwrap();
        assert_eq!(loaded.active, Some(2));
        assert_eq!(loaded.accounts[&1].token, "ta");
        let mut with_session = two();
        with_session
            .accounts
            .get_mut(&1)
            .unwrap()
            .session
            .current_tenant = Some(tenant(7));
        with_session.save(dir.path()).unwrap();
        let reloaded = Accounts::load(dir.path()).unwrap();
        assert_eq!(
            reloaded.accounts[&1]
                .session
                .current_tenant
                .as_ref()
                .map(|t| t.id),
            Some(7)
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(Accounts::path(dir.path()))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn a_missing_file_is_no_accounts_and_a_corrupt_one_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Accounts::load(dir.path()).unwrap().is_empty());
        fs::write(Accounts::path(dir.path()), "{ nope").unwrap();
        assert!(Accounts::load(dir.path()).is_err());
    }
}
