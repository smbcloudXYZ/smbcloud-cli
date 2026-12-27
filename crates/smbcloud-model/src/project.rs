use {
    crate::{app_auth::AuthApp, ar_date_format, runner::Runner, tenant::Tenant},
    chrono::{DateTime, Utc},
    serde::{Deserialize, Serialize},
    serde_repr::{Deserialize_repr, Serialize_repr},
    std::fmt::Display,
    tsync::tsync,
};

fn default_datetime() -> DateTime<Utc> {
    DateTime::UNIX_EPOCH
}

/// How the project's files are delivered to the server.
///
/// `Git`   — the classic smbCloud flow: push to a remote git repo, the server
///           builds and restarts the process.
/// `Rsync` — files are transferred directly with rsync over SSH; no build step
///           runs on the server. Ideal for pre-built static sites or assets.
#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
#[tsync]
pub enum DeploymentMethod {
    #[default]
    Git = 0,
    Rsync = 1,
}

impl Display for DeploymentMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeploymentMethod::Git => write!(f, "Git"),
            DeploymentMethod::Rsync => write!(f, "Rsync"),
        }
    }
}

#[derive(Deserialize, Debug, Serialize, Clone, Default)]
pub struct Config {
    /// Legacy project field — kept for backward compatibility during migration.
    pub current_project: Option<Project>,
    /// The active App for CLI deploy operations.
    #[serde(default)]
    pub current_frontend_app: Option<crate::app::App>,
    pub current_auth_app: Option<AuthApp>,
    /// The tenant selected with `smb tenant use`. Determines which workspace
    /// tenant-scoped operations (e.g. `smb project new`) target — the API
    /// falls back to the user's personal tenant when this isn't set.
    #[serde(default)]
    pub current_tenant: Option<Tenant>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
#[tsync]
pub struct Project {
    /// Umbrella smbCloud workspace ID.
    pub id: i32,
    /// The tenant this project belongs to. Optional for older API responses
    /// that predate the tenant/workspace split.
    #[serde(default)]
    pub tenant_id: Option<i64>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub runner: Runner,
    /// Defaults to `Git` when absent (older API responses won't include the field).
    #[serde(default)]
    pub deployment_method: DeploymentMethod,
    pub path: Option<String>,
    pub repository: Option<String>,
    pub description: Option<String>,
    /// The deployable app's id. Optional during the migration away from
    /// project-as-app semantics. Read it with [`Project::deploy_app_id`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    /// The old name of `app_id`. Older CLIs read only this one, so it is still
    /// what the CLI writes to `.smb/config.toml`.
    pub frontend_app_id: Option<String>,
    /// Repo ID backing this deploy target. Optional until the API exposes it
    /// consistently to the CLI.
    pub deploy_repo_id: Option<i64>,
    /// Approved rsync host override for deployments that do not use the
    /// runner's default static tier.
    #[serde(default)]
    pub rsync_host: Option<String>,
    /// Repo-relative app path for monorepo targets, e.g. "apps/web/console".
    pub source_path: Option<String>,
    #[serde(default = "default_datetime")]
    pub created_at: DateTime<Utc>,
    #[serde(default = "default_datetime")]
    pub updated_at: DateTime<Utc>,
    /// Deployment kind, e.g. "vite-spa", "sveltekit", "nextjs-ssr", "astro-ssr", or "rust".
    pub kind: Option<String>,
    /// Local source directory to build from, e.g. "frontend/connected-devices"
    /// or a Rust crate root like ".".
    /// Used by local-build deploys such as vite-spa, sveltekit, nextjs-ssr, and rust.
    /// Distinct from `path`, which is the remote destination on the server.
    pub source: Option<String>,
    /// Build output directory relative to `source`, e.g. "dist".
    pub output: Option<String>,
    /// Package manager to use for the build step, e.g. "pnpm".
    pub package_manager: Option<String>,
    /// PM2 process name to restart after a nextjs-ssr deploy, e.g. "my-app".
    /// Matches the name passed to `pm2 start` on the server.
    pub pm2_app: Option<String>,
    /// Environment variables to seed into the PM2 ecosystem `env_production` block.
    /// Populated from the server-side App record; not written to `.smb/config.toml`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pm2_env: Option<std::collections::HashMap<String, serde_json::Value>>,
    /// Runtime supervisor. For `nextjs-ssr` apps: `"pm2"` (default) or
    /// `"systemd"`. When `"systemd"`, the deploy restart step drives a git-owned
    /// `systemctl --user restart <pm2_app>.service` (created by the
    /// pm2-to-systemd migration) instead of `pm2 delete`/`pm2 start`.
    /// `pm2_app` is still used as the unit name.
    /// For `rust` apps: `"nohup"` (default) or `"systemd"`, with
    /// `<binary_name>.service` as the user unit name.
    pub process_manager: Option<String>,
    /// Port the standalone server binds to (default: 3000). Must match nginx upstream configuration.
    #[serde(default)]
    pub port: Option<u16>,
    /// HTTP path polled after a `rust` deploy restart, e.g. `"/health"`. Used
    /// together with `port`: the deploy requests
    /// `http://127.0.0.1:<port><health_path>` until it succeeds, and rolls back
    /// to the previous binary if it does not.
    #[serde(default)]
    pub health_path: Option<String>,
    /// Path to a shared lib directory to rsync to the server before deploying,
    /// e.g. "lib". Used by Rails apps that depend on native gems built from
    /// monorepo-level source. Relative to the repo root.
    pub shared_lib: Option<String>,
    /// SSH command to run on the server after rsyncing the shared lib,
    /// e.g. "cd ~/lib/gems/gem_error_codes && rbenv local 3.4.2 && bundle install && bundle exec rake compile".
    pub compile_cmd: Option<String>,
    /// Install command override, e.g. "pnpm install --frozen-lockfile".
    #[serde(default)]
    pub install_command: Option<String>,
    /// Rust binary filename to upload and restart, e.g. "onde-cloud".
    /// When absent, the CLI falls back to the Cargo package name.
    pub binary_name: Option<String>,
    /// Rust target triple used for local cross-compilation before upload,
    /// e.g. "x86_64-unknown-linux-gnu".
    pub rust_target: Option<String>,
    /// Swift SDK identifier used to cross-compile a Swift/Vapor app for Linux,
    /// e.g. "x86_64-swift-linux-musl" (the Static Linux SDK). Defaults to
    /// "x86_64-swift-linux-musl" when absent. Built natively on the host with
    /// `swift build --swift-sdk <id>` — no Docker, no emulation.
    pub swift_sdk: Option<String>,
    /// Optional toolchain identifier passed via the `TOOLCHAINS` env var when
    /// cross-compiling Swift. Needed on macOS where the default `swift` is
    /// Apple's Xcode toolchain (which lacks `lld`); point it at an installed
    /// swift.org toolchain, e.g. "swift" (resolves to swift-latest) or a bundle
    /// id like "org.swift.632202605101a". Unnecessary when `swift` is already a
    /// swift.org toolchain (e.g. via swiftly).
    pub swift_toolchain: Option<String>,
    /// Shell command run on the deploying machine, in the directory holding
    /// `.smb/`, before anything is built or uploaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_build: Option<String>,
    /// Shell command run on the server, in the app directory, after a `rust`
    /// binary is uploaded and before it replaces the live one, e.g. a database
    /// backup. A failure leaves the live binary in place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_launch: Option<String>,
    /// URLs that must answer with a success status once the deploy is done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_urls: Option<Vec<String>>,
}

impl Project {
    /// The app this target deploys, from `app_id` or `frontend_app_id`.
    pub fn deploy_app_id(&self) -> Option<String> {
        self.app_id.clone().or_else(|| self.frontend_app_id.clone())
    }

    /// Whether `app_id` and `frontend_app_id` name two different apps.
    pub fn has_conflicting_app_ids(&self) -> bool {
        match (&self.app_id, &self.frontend_app_id) {
            (Some(app_id), Some(old)) => !app_id.eq_ignore_ascii_case(old),
            _ => false,
        }
    }
}

impl Display for Project {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ID: {}, Name: {}", self.id, self.name,)
    }
}
/// Payload for creating the umbrella workspace. Deploy concerns (runner,
/// repository, deployment method) live on the App, not the Project.
#[derive(Serialize, Debug, Deserialize, Clone)]
#[tsync]
pub struct ProjectCreate {
    pub name: String,
    pub description: String,
}

#[derive(Deserialize, Serialize, Debug)]
#[tsync]
pub struct Deployment {
    pub id: i32,
    pub project_id: i32,
    pub frontend_app_id: Option<String>,
    pub frontend_app_name: Option<String>,
    pub commit_hash: String,
    pub status: DeploymentStatus,
    #[serde(with = "ar_date_format")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "ar_date_format")]
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, Serialize, Debug)]
pub struct DeploymentPayload {
    pub commit_hash: String,
    pub status: DeploymentStatus,
    pub frontend_app_id: Option<String>,
}

#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy)] // Added Clone, Copy
#[repr(u8)]
#[tsync]
pub enum DeploymentStatus {
    Started = 0,
    Failed,
    Done,
}

impl Display for DeploymentStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeploymentStatus::Started => write!(f, "🚀"),
            DeploymentStatus::Failed => write!(f, "❌"),
            DeploymentStatus::Done => write!(f, "✅"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn test_project_create() {
        let project_create = ProjectCreate {
            name: "test".to_owned(),
            description: "test".to_owned(),
        };
        let json = json!({
            "name": "test",
            "description": "test"
        });
        assert_eq!(serde_json::to_value(project_create).unwrap(), json);
    }

    #[test]
    fn test_deployment_status_display() {
        assert_eq!(format!("{}", DeploymentStatus::Started), "🚀");
        assert_eq!(DeploymentStatus::Started.to_string(), "🚀");

        assert_eq!(format!("{}", DeploymentStatus::Failed), "❌");
        assert_eq!(DeploymentStatus::Failed.to_string(), "❌");

        assert_eq!(format!("{}", DeploymentStatus::Done), "✅");
        assert_eq!(DeploymentStatus::Done.to_string(), "✅");
    }
}
