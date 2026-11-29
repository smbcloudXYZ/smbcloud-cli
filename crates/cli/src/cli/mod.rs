use {
    crate::{account, cloud_auth, flags, gresiq, mail, project, run, tenant},
    clap::{Parser, Subcommand, ValueEnum},
    smbcloud_network::environment::Environment,
    spinners::Spinner,
    std::path::PathBuf,
};

pub struct CommandResult {
    pub spinner: Spinner,
    pub symbol: String,
    pub msg: String,
}

impl CommandResult {
    pub fn stop_and_persist(mut self) {
        self.spinner.stop_and_persist(&self.symbol, self.msg);
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum McpScope {
    #[default]
    Cloud,
    Automation,
}

#[derive(Parser)]
#[clap(author, version, about)]
pub struct Cli {
    /// Environment: dev, production
    #[arg(short, long, env = "ENVIRONMENT", default_value = "production")]
    pub environment: Environment,

    /// Log level: trace, debug, info, warn, error, off
    #[clap(short, long, global = true)]
    pub log_level: Option<String>,

    /// Non-interactive mode for CI/automation: disable prompts. Confirmations
    /// use their default; prompts that need real input fail fast instead of
    /// blocking. Also enabled by SMB_CI=1 or the conventional CI env var.
    #[arg(long, global = true, env = "SMB_CI")]
    pub ci: bool,

    /// Full-screen TUI mode: render read commands in an interactive ratatui
    /// view instead of plain text. Mutually exclusive with --mcp.
    #[arg(long, global = true, conflicts_with = "mcp")]
    pub tui: bool,

    /// Run as an MCP (Model Context Protocol) server over stdio instead of a
    /// one-shot command. Implies non-interactive; the subcommand is ignored.
    #[arg(long, global = true)]
    pub mcp: bool,

    /// MCP tool profile to expose. Cloud serves smbCloud resources; automation
    /// serves cross-platform mobile and TV device tools.
    #[arg(
        long = "scope",
        global = true,
        value_enum,
        default_value_t,
        requires = "mcp"
    )]
    pub mcp_scope: McpScope,

    /// Run as an ACP (Agent Client Protocol) agent over stdio, for editors.
    /// The subcommand is ignored.
    #[arg(long, conflicts_with_all = ["mcp", "tui"])]
    pub acp: bool,

    /// Choose the agent's model provider and store its API key.
    #[arg(long, hide = true, conflicts_with = "mcp")]
    pub setup: bool,

    /// List the models the agent's provider serves.
    #[arg(long, hide = true, conflicts_with = "mcp")]
    pub list_models: bool,

    /// With --acp, run the agent's file changes, commands and smbCloud changes
    /// without asking.
    #[arg(long, hide = true, requires = "acp")]
    pub yolo: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "Your account info.", display_order = 3)]
    Me {},
    #[clap(
        about = "Deploy project. This is smb main command. Requires an smbCloud account.",
        display_order = 0
    )]
    Deploy {
        /// Name of the sub-project to deploy (for monorepo configs with [[projects]]).
        /// Matches the `name` field in .smb/config.toml. Omit to deploy the root project.
        #[arg(short, long)]
        project: Option<String>,
        /// Apps published over HTTPS only (refused on SSH-deployed apps): print the
        /// app, the file list and the total size, then stop before anything is uploaded.
        #[arg(long)]
        dry_run: bool,
        /// Apps published over HTTPS only (refused on SSH-deployed apps): skip the
        /// build and ship the existing output directory.
        #[arg(long)]
        prebuilt: bool,
    },
    #[clap(
        about = "Initialize project. Requires an smbCloud account.",
        display_order = 1
    )]
    Init {},
    #[clap(about = "Login to your account.", display_order = 2)]
    Login {},
    #[clap(about = "Logout from your account.", display_order = 3)]
    Logout {},
    #[clap(about = "Manage your account.")]
    Account {
        #[clap(subcommand)]
        command: account::cli::Commands,
    },
    #[clap(about = "Manage your projects.")]
    Project {
        #[clap(subcommand)]
        command: project::cli::Commands,
    },
    #[clap(about = "Inspect and tag Run runners (admin only).")]
    Run {
        #[clap(subcommand)]
        command: run::Commands,
    },
    #[clap(about = "Manage your tenants.")]
    Tenant {
        #[clap(subcommand)]
        command: tenant::cli::Commands,
    },
    #[clap(about = "Manage smbCloud Flags, a project's feature flags.")]
    Flags {
        #[clap(subcommand)]
        command: flags::Commands,
    },
    #[clap(about = "Manage a project's GresIQ app and its keys.")]
    Gresiq {
        #[clap(subcommand)]
        command: gresiq::Commands,
    },
    #[clap(about = "Manage smbCloud Mail.")]
    Mail {
        #[clap(subcommand)]
        command: mail::cli::Commands,
    },
    #[clap(about = "Manage smbCloud Auth apps.")]
    Auth {
        #[clap(subcommand)]
        command: cloud_auth::cli::Commands,
    },
    #[clap(about = "Chat with the smbCloud agent in your terminal.")]
    Agent {
        /// Run file changes, commands and smbCloud changes without asking.
        #[arg(long)]
        yolo: bool,
    },
    #[clap(about = "Run and control XCRS ControlKit on Apple devices.")]
    ControlKit {
        #[clap(subcommand)]
        command: ControlKitCommands,
    },
    #[clap(
        about = "Migrate local .smb/config.toml deploy fields to the smbCloud server.",
        display_order = 4
    )]
    Migrate {},
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_defaults_to_cloud_scope() {
        let cli = Cli::try_parse_from(["smb", "--mcp"]).expect("MCP arguments should parse");

        assert_eq!(cli.mcp_scope, McpScope::Cloud);
    }

    #[test]
    fn mcp_accepts_automation_scope() {
        let cli = Cli::try_parse_from(["smb", "--mcp", "--scope", "automation"])
            .expect("automation MCP arguments should parse");

        assert_eq!(cli.mcp_scope, McpScope::Automation);
    }

    #[test]
    fn acp_runs_without_a_subcommand() {
        let cli = Cli::try_parse_from(["smb", "--acp", "--yolo"]).expect("ACP should parse");

        assert!(cli.acp && cli.yolo);
        assert!(cli.command.is_none());
    }

    #[test]
    fn acp_rejects_the_other_interfaces() {
        assert!(Cli::try_parse_from(["smb", "--acp", "--mcp"]).is_err());
        assert!(Cli::try_parse_from(["smb", "--acp", "--tui"]).is_err());
    }

    // An ACP client runs terminal auth by adding `--setup` to the agent's
    // arguments, which may already include `--acp`.
    #[test]
    fn setup_parses_alone_and_after_acp() {
        for arguments in [&["smb", "--setup"][..], &["smb", "--acp", "--setup"][..]] {
            let cli = Cli::try_parse_from(arguments).expect("setup should parse");

            assert!(cli.setup);
        }
    }

    #[test]
    fn scope_requires_mcp_mode() {
        // `Cli` has no `Debug` impl (clap's `Parser` doesn't require one), so
        // `expect_err`/`unwrap_err` (which bound the `Ok` type on `Debug`)
        // don't apply here; match the `Result` instead.
        let result = Cli::try_parse_from(["smb", "--scope", "automation"]);
        let error = match result {
            Err(error) => error,
            Ok(_) => panic!("scope without MCP mode should be rejected"),
        };

        assert_eq!(
            error.kind(),
            clap::error::ErrorKind::MissingRequiredArgument
        );
    }
}

#[derive(Subcommand)]
pub enum ControlKitCommands {
    #[clap(about = "Build a signed ControlKit XCTest runner for a physical device.")]
    Build {
        #[arg(long)]
        project_path: PathBuf,
        #[arg(long, default_value = "ControlKit")]
        scheme: String,
        #[arg(long, default_value = "Release")]
        configuration: String,
        #[arg(long)]
        device_udid: String,
        #[arg(long)]
        derived_data_path: PathBuf,
    },
    #[clap(about = "Start a built ControlKit XCTest runner on a physical device.")]
    Start {
        #[arg(long)]
        device_udid: String,
        #[arg(long)]
        xctestrun_path: PathBuf,
        #[arg(long, default_value = "::")]
        listen_host: String,
        #[arg(long, default_value_t = 12004)]
        listen_port: u16,
        #[arg(long, default_value_t = 120)]
        timeout_seconds: u64,
        #[arg(long)]
        log_path: Option<PathBuf>,
    },
    #[clap(about = "Call a running ControlKit JSON-RPC method.")]
    Call {
        #[arg(long, required_unless_present = "host", conflicts_with = "host")]
        device_udid: Option<String>,
        #[arg(long, conflicts_with = "device_udid")]
        host: Option<String>,
        #[arg(long, default_value_t = 12004)]
        port: u16,
        #[arg(long)]
        method: String,
        #[arg(long, default_value = "{}")]
        params: String,
    },
}
