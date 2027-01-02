use {
    crate::{
        account, admin_settings, analytics, cloud_auth, crm, domains, flags, gresiq, mail,
        onboarding, project, run, storage, tenant,
    },
    clap::{Args, Parser, Subcommand, ValueEnum},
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

    /// Act as this logged-in account (its email or id) without switching to it.
    /// With --mcp or `smb agent`, the session is locked to it.
    #[arg(long, global = true, env = "SMB_ACCOUNT", value_name = "ACCOUNT")]
    pub account: Option<String>,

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
        /// Deploy every [[projects]] entry in the order .smb/config.toml lists them,
        /// stopping at the first failure.
        #[arg(long, conflicts_with = "project")]
        all: bool,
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
    #[clap(
        about = "Login to your account. Run it again to add another account.",
        display_order = 2
    )]
    Login {},
    #[clap(
        about = "Logout from the active account, or the one named with --user.",
        display_order = 3
    )]
    Logout {
        /// Email of the account to log out of. Defaults to the active one.
        #[arg(short, long)]
        user: Option<String>,
    },
    #[clap(
        about = "Switch the active account. With two accounts it toggles.",
        display_order = 4
    )]
    Switch {
        /// Email of the account to switch to.
        email: Option<String>,
    },
    #[clap(about = "Manage your account.")]
    Account {
        #[clap(subcommand)]
        command: account::cli::Commands,
    },
    #[clap(about = "Say who you are and see what to do next.")]
    Onboarding {
        #[clap(subcommand)]
        command: onboarding::Commands,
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
    #[clap(about = "Platform administration (admin only).")]
    Admin {
        #[clap(subcommand)]
        command: AdminCommands,
    },
    #[clap(about = "Manage your team's smbCloud CRM.")]
    Crm {
        #[clap(subcommand)]
        command: crm::Commands,
    },
    #[clap(about = "Search for, buy and list domain names.")]
    Domains {
        #[clap(subcommand)]
        command: domains::Commands,
    },
    #[clap(about = "GresIQ Analytics: a project's sites, visits and UTM campaigns.")]
    Analytics {
        #[clap(subcommand)]
        command: analytics::Commands,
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
    #[clap(about = "Manage a project's smbCloud Storage: its server key and buckets.")]
    Storage {
        #[clap(subcommand)]
        command: storage::Commands,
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
    #[clap(about = "Chat with the smbCloud agent, or serve it to an editor with --acp.")]
    Agent(AgentArgs),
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
    #[clap(about = "Manage an app's environment variables.", display_order = 5)]
    Env {
        #[command(subcommand)]
        command: EnvCommands,
    },
}

/// Which app an `smb env` command acts on.
#[derive(clap::Args)]
pub struct EnvTarget {
    /// The app's id. Without it, the app in .smb/config.toml.
    #[arg(long)]
    pub app: Option<String>,
    /// In a monorepo, the [[projects]] entry whose app to use.
    #[arg(long, conflicts_with = "app")]
    pub project: Option<String>,
}

#[derive(Subcommand)]
pub enum EnvCommands {
    /// List the names and when each last changed. Never shows a value.
    List {
        #[command(flatten)]
        target: EnvTarget,
    },
    /// Set one variable. Asks for the value without showing it.
    Set {
        /// The name only. KEY=value is refused, because it stays in the shell history.
        key: String,
        /// Read the value from standard input instead of asking. One trailing line break is dropped.
        #[arg(long)]
        stdin: bool,
        #[command(flatten)]
        target: EnvTarget,
    },
    /// Set every variable in an env file. Variables not in the file are kept.
    Import {
        /// The file to read, or - for standard input (which needs --yes).
        file: std::path::PathBuf,
        /// Do not ask first.
        #[arg(short, long)]
        yes: bool,
        #[command(flatten)]
        target: EnvTarget,
    },
    /// Remove one variable.
    Unset {
        key: String,
        /// Do not ask first.
        #[arg(short, long)]
        yes: bool,
        #[command(flatten)]
        target: EnvTarget,
    },
    /// Write the app's variables to an env file (mode 600), as KEY='value' lines a
    /// shell or systemd reads. For deploys that do not run `smb deploy`. Uses
    /// SMB_TOKEN when set. Values are never printed.
    Export {
        /// The app's id (app_id in .smb/config.toml).
        #[arg(long)]
        app: String,
        /// Where to write the file.
        #[arg(short, long)]
        output: std::path::PathBuf,
    },
}

/// `smb agent`. With no flags it opens the terminal UI.
#[derive(Args, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AgentArgs {
    /// Speak ACP (Agent Client Protocol) over stdio, for editors.
    #[arg(long)]
    pub acp: bool,

    /// Sign in with Onde Inference in your browser.
    #[arg(long, conflicts_with_all = ["setup", "list_models"])]
    pub login: bool,

    /// Choose the model provider and paste its API key. Takes precedence over
    /// --acp, because an ACP client signs in by adding --setup to the agent's
    /// own arguments.
    #[arg(long)]
    pub setup: bool,

    /// List the models the configured provider serves.
    #[arg(long, conflicts_with = "setup")]
    pub list_models: bool,

    /// Run file changes, commands and smbCloud changes without asking.
    #[arg(long)]
    pub yolo: bool,
}

/// What naming an account means for a command.
#[derive(Debug, PartialEq, Eq)]
pub enum AccountUse {
    /// The command acts as the account.
    Acts,
    /// The same, but the command would also read a deploy token.
    ActsOrDeployToken,
    /// The command touches no account, or shows all of them.
    None,
    /// The command changes which accounts are logged in, and names them itself.
    Refused,
}

impl Cli {
    pub fn account_use(&self) -> AccountUse {
        use account::cli::Commands as AccountCommands;

        // --mcp ignores the subcommand.
        if self.mcp {
            return AccountUse::Acts;
        }
        match &self.command {
            None | Some(Commands::ControlKit { .. }) => AccountUse::None,
            Some(Commands::Login {} | Commands::Logout { .. } | Commands::Switch { .. }) => {
                AccountUse::Refused
            }
            Some(Commands::Account { command }) => match command {
                AccountCommands::List {} | AccountCommands::Projects { .. } => AccountUse::None,
                AccountCommands::Signup {}
                | AccountCommands::Login {}
                | AccountCommands::Logout { .. }
                | AccountCommands::Switch { .. }
                | AccountCommands::Forgot {} => AccountUse::Refused,
            },
            Some(Commands::Deploy { .. } | Commands::Env { .. }) => AccountUse::ActsOrDeployToken,
            Some(_) => AccountUse::Acts,
        }
    }

    /// The `smb agent` arguments, when that is the command. The agent has its own
    /// interface, so it refuses the global --mcp and --tui. clap cannot express a
    /// conflict between a global flag and a subcommand's flag.
    pub fn agent_args(&self) -> Result<Option<AgentArgs>, &'static str> {
        match self.command {
            Some(Commands::Agent(_)) if self.mcp || self.tui => {
                Err("`smb agent` cannot be combined with --mcp or --tui.")
            }
            Some(Commands::Agent(args)) => Ok(Some(args)),
            _ => Ok(None),
        }
    }
}

#[derive(Subcommand)]
pub enum AdminCommands {
    #[clap(about = "Read and change platform settings.")]
    Settings {
        #[clap(subcommand)]
        command: admin_settings::Commands,
    },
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

    fn parse(arguments: &[&str]) -> Cli {
        Cli::try_parse_from(arguments).expect("the arguments should parse")
    }

    #[test]
    fn the_account_can_be_named_before_or_after_the_command() {
        for arguments in [
            ["smb", "--account", "me@example.com", "me"],
            ["smb", "me", "--account", "me@example.com"],
        ] {
            assert_eq!(parse(&arguments).account.as_deref(), Some("me@example.com"));
        }
    }

    #[test]
    fn commands_that_change_the_logins_refuse_a_named_account() {
        for (arguments, expected) in [
            (vec!["smb", "me"], AccountUse::Acts),
            (vec!["smb", "deploy"], AccountUse::ActsOrDeployToken),
            (vec!["smb", "--mcp"], AccountUse::Acts),
            (vec!["smb", "account", "list"], AccountUse::None),
            (vec!["smb", "account", "projects"], AccountUse::None),
            (vec!["smb", "login"], AccountUse::Refused),
            (vec!["smb", "logout"], AccountUse::Refused),
            (vec!["smb", "switch"], AccountUse::Refused),
            (vec!["smb", "account", "logout"], AccountUse::Refused),
        ] {
            assert_eq!(parse(&arguments).account_use(), expected, "{arguments:?}");
        }
    }

    fn agent_args(arguments: &[&str]) -> Option<AgentArgs> {
        Cli::try_parse_from(arguments).ok()?.agent_args().ok()?
    }

    #[test]
    fn acp_lives_under_the_agent_subcommand() {
        let args = agent_args(&["smb", "agent", "--acp", "--yolo"]).expect("agent ACP");

        assert!(args.acp && args.yolo);
        assert!(Cli::try_parse_from(["smb", "--acp"]).is_err());
        assert!(Cli::try_parse_from(["smb", "--setup"]).is_err());
    }

    #[test]
    fn login_is_its_own_action() {
        assert!(
            agent_args(&["smb", "agent", "--login"])
                .expect("login")
                .login
        );
        for clash in [
            &["smb", "agent", "--login", "--setup"][..],
            &["smb", "agent", "--login", "--list-models"][..],
        ] {
            assert!(Cli::try_parse_from(clash).is_err(), "{clash:?}");
        }
    }

    #[test]
    fn bare_agent_opens_the_terminal_ui() {
        assert_eq!(agent_args(&["smb", "agent"]), Some(AgentArgs::default()));
    }

    #[test]
    fn agent_acp_rejects_the_other_interfaces() {
        for arguments in [
            &["smb", "agent", "--acp", "--mcp"][..],
            &["smb", "--tui", "agent", "--acp"][..],
        ] {
            let cli = Cli::try_parse_from(arguments).expect("the flags parse");
            assert!(cli.agent_args().is_err());
        }
    }

    // An ACP client runs terminal auth by appending `--setup` to the agent's
    // own arguments, so `smb agent --acp` becomes `smb agent --acp --setup`.
    #[test]
    fn setup_parses_alone_and_after_acp() {
        for arguments in [
            &["smb", "agent", "--setup"][..],
            &["smb", "agent", "--acp", "--setup"][..],
        ] {
            assert!(agent_args(arguments).expect("setup should parse").setup);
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
