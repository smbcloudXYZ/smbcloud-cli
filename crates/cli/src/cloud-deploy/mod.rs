pub mod config;
pub mod env_file;
pub mod env_vars;
mod git;
mod hooks;
pub mod process_deploy;
pub mod process_deploy_artifact;
pub mod process_deploy_astro_ssr;
pub mod process_deploy_nextjs_ssr;
pub mod process_deploy_rails;
pub mod process_deploy_rust;
pub mod process_deploy_static_site;
pub mod process_deploy_swift;
pub mod process_migrate;
mod project_account;
mod remote_messages;
pub(crate) mod setup_create_new_project;
pub(crate) mod setup_project;
pub(crate) mod setup_select_project;

use {
    anyhow::{anyhow, Result},
    smbcloud_deploy::RsyncTransport,
    smbcloud_model::runner::Runner,
    smbcloud_utils::config::Config,
};

// The pinned host keys live in the engine crate. Re-export them here so the
// strategy modules that build their own pinned-SSH commands can keep using
// `deploy::known_hosts`.
pub(crate) use smbcloud_deploy::known_hosts;

/// Build the rsync transport for the current project.
///
/// This resolves the front-end-specific bits the engine deliberately doesn't
/// know about: the server host (from the runner or an approved override), the remote path (from config,
/// defaulting to `apps/web/<name>`), and the user's local SSH identity file.
pub(crate) fn rsync_transport(
    config: &Config,
    runner: &Runner,
    user_id: i32,
) -> Result<RsyncTransport> {
    let home = dirs::home_dir().ok_or_else(|| anyhow!("Could not determine home directory"))?;
    let identity_file = home.join(".ssh").join(format!("id_{user_id}@smbcloud"));

    let remote_path = match &config.project.path {
        Some(path) => path.clone(),
        None => format!("apps/web/{}", config.project.name),
    };

    let rsync_host = resolve_rsync_host(config.project.rsync_host.as_deref(), runner)?;

    Ok(RsyncTransport::new(rsync_host, remote_path, identity_file))
}

/// The SSH host for this project: its `rsync_host` override when set, else the
/// runner's default. Every deploy path must get the host from here.
pub(crate) fn project_rsync_host(config: &Config) -> Result<String> {
    resolve_rsync_host(config.project.rsync_host.as_deref(), &config.project.runner)
}

pub(crate) fn resolve_rsync_host(configured_host: Option<&str>, runner: &Runner) -> Result<String> {
    let host = configured_host
        .map(str::to_owned)
        .unwrap_or_else(|| runner.rsync_host());

    if !known_hosts::is_pinned_host(&host) {
        return Err(anyhow!(
            "Unsupported rsync host '{host}'. Choose a smbCloud host with a pinned SSH key."
        ));
    }

    Ok(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_rsync_host_overrides_runner_default() {
        let host = resolve_rsync_host(Some("api-1.smbcloud.xyz"), &Runner::NodeJs)
            .expect("pinned host should be accepted");

        assert_eq!(host, "api-1.smbcloud.xyz");
    }

    #[test]
    fn unpinned_rsync_host_is_rejected() {
        let result = resolve_rsync_host(Some("example.com"), &Runner::NodeJs);

        assert!(result.is_err());
    }

    fn rust_config(rsync_host: Option<&str>) -> Config {
        let toml = format!(
            "name = \"x\"\n[project]\nid = 1\nname = \"x\"\nrunner = {}\nkind = \"rust\"\n{}",
            Runner::Rust as u8,
            rsync_host
                .map(|host| format!("rsync_host = \"{host}\"\n"))
                .unwrap_or_default()
        );
        toml::from_str(&toml).expect("config parses")
    }

    #[test]
    fn rust_project_honours_configured_rsync_host() {
        let host = project_rsync_host(&rust_config(Some("api.smbcloud.xyz")))
            .expect("pinned host should be accepted");

        assert_eq!(host, "api.smbcloud.xyz");
    }

    #[test]
    fn rust_project_without_rsync_host_uses_runner_default() {
        let host = project_rsync_host(&rust_config(None)).expect("runner host is pinned");

        assert_eq!(host, "api-1.smbcloud.xyz");
    }

    #[test]
    fn rust_project_with_unpinned_rsync_host_is_rejected() {
        assert!(project_rsync_host(&rust_config(Some("example.com"))).is_err());
    }
}
