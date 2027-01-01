//! Which account deploys which project on this computer.
//!
//! `project-accounts.json` sits next to `accounts.json` and holds ids only, no
//! emails or tokens. It is never written into a repository: who may deploy a
//! project from here says nothing about anybody else's computer.

use {
    crate::{
        accounts::{self, Accounts},
        cli::CommandResult,
        ui::{succeed_message, succeed_symbol},
    },
    anyhow::{Context, Result},
    serde::{Deserialize, Serialize},
    smbcloud_network::environment::Environment,
    spinners::Spinner,
    std::{
        collections::BTreeMap,
        fs,
        io::{ErrorKind, Write},
        path::Path,
    },
};

const FILE_NAME: &str = "project-accounts.json";
const LOCK_NAME: &str = "project-accounts.lock";

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ProjectAccounts {
    /// Project id to account id.
    #[serde(default)]
    projects: BTreeMap<i32, i32>,
}

impl ProjectAccounts {
    /// A missing file is nothing remembered. An unreadable one is an error, so
    /// that a deploy does not quietly use another account than the chosen one.
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join(FILE_NAME);
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .with_context(|| format!("{} is not valid JSON.", path.display())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("Could not read {}.", path.display())),
        }
    }

    pub fn get(&self, project: i32) -> Option<i32> {
        self.projects.get(&project).copied()
    }

    pub fn remember(dir: &Path, project: i32, account: i32) -> Result<()> {
        Self::update(dir, |all| {
            all.projects.insert(project, account);
        })
    }

    /// Returns whether there was anything to forget.
    pub fn forget(dir: &Path, project: i32) -> Result<bool> {
        Self::update(dir, |all| all.projects.remove(&project).is_some())
    }

    /// Apply `change` to what is on disk now, under a lock. The temporary file
    /// is owner-only from the start.
    fn update<T>(dir: &Path, change: impl FnOnce(&mut Self) -> T) -> Result<T> {
        fs::create_dir_all(dir).with_context(|| format!("Could not create {}.", dir.display()))?;
        let _lock = accounts::lock(dir, LOCK_NAME)?;
        let mut all = Self::load(dir)?;
        let changed = change(&mut all);

        let path = dir.join(FILE_NAME);
        let context = || format!("Could not write {}.", path.display());
        let mut file = tempfile::NamedTempFile::new_in(dir).with_context(context)?;
        file.write_all(serde_json::to_string_pretty(&all)?.as_bytes())
            .with_context(context)?;
        file.as_file().sync_all().with_context(context)?;
        file.persist(&path).with_context(context)?;
        Ok(changed)
    }
}

/// `smb account projects`.
pub fn process_projects(env: Environment, forget: Option<i32>) -> Result<CommandResult> {
    let dir = Accounts::dir(env)?;
    let msg = match forget {
        Some(project) if ProjectAccounts::forget(&dir, project)? => {
            format!("Forgot the account for project {project}.")
        }
        Some(project) => format!("No account is remembered for project {project}."),
        None => listing(&ProjectAccounts::load(&dir)?, &Accounts::load(&dir)?),
    };
    Ok(CommandResult {
        spinner: Spinner::new(spinners::Spinners::Hamburger, String::new()),
        symbol: succeed_symbol(),
        msg: succeed_message(&msg),
    })
}

fn listing(all: &ProjectAccounts, accounts: &Accounts) -> String {
    if all.projects.is_empty() {
        return "No account is remembered for any project.".to_string();
    }
    all.projects
        .iter()
        .map(|(project, id)| match accounts.accounts.get(id) {
            Some(account) => format!("project {project}: {}", account.email),
            None => format!("project {project}: account {id}, not logged in"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_remembered_and_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(ProjectAccounts::load(dir.path()).unwrap().get(10), None);

        ProjectAccounts::remember(dir.path(), 10, 1).unwrap();
        ProjectAccounts::remember(dir.path(), 20, 2).unwrap();
        ProjectAccounts::remember(dir.path(), 10, 2).unwrap();
        let all = ProjectAccounts::load(dir.path()).unwrap();
        assert_eq!((all.get(10), all.get(20)), (Some(2), Some(2)));

        assert!(ProjectAccounts::forget(dir.path(), 10).unwrap());
        assert!(!ProjectAccounts::forget(dir.path(), 10).unwrap());
        assert_eq!(ProjectAccounts::load(dir.path()).unwrap().get(20), Some(2));
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        ProjectAccounts::remember(dir.path(), 10, 1).unwrap();
        let mode = fs::metadata(dir.path().join(FILE_NAME))
            .unwrap()
            .permissions();
        assert_eq!(mode.mode() & 0o777, 0o600);
    }

    #[test]
    fn a_broken_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(FILE_NAME), "{").unwrap();
        assert!(ProjectAccounts::load(dir.path()).is_err());
        assert!(ProjectAccounts::remember(dir.path(), 10, 1).is_err());
    }

    #[test]
    fn the_listing_names_accounts_and_no_tokens() {
        let dir = tempfile::tempdir().unwrap();
        ProjectAccounts::remember(dir.path(), 10, 1).unwrap();
        ProjectAccounts::remember(dir.path(), 20, 9).unwrap();
        let mut accounts = Accounts::default();
        accounts.upsert(1, "one@example.com", "secret");
        let text = listing(&ProjectAccounts::load(dir.path()).unwrap(), &accounts);
        assert_eq!(
            text,
            "project 10: one@example.com\nproject 20: account 9, not logged in"
        );
    }
}
