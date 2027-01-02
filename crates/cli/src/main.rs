use {
    anyhow::{anyhow, Result},
    clap::{CommandFactory, Parser},
    console::style,
    smbcloud_cli::{
        account::{
            login::process_login, logout::process_logout, me::process_me, process_account,
            session::explain_refusal, switch::process_switch,
        },
        account_context,
        admin_settings::process_admin_settings,
        agent,
        analytics::process_analytics,
        cli::{AccountUse, AdminCommands, AgentArgs, Cli, CommandResult, Commands},
        cloud_auth::process::process_cloud_auth,
        controlkit::process_controlkit,
        crm::process_crm,
        deploy::{
            env_vars::process_env,
            process_deploy::{process_deploy, process_deploy_all, DeployOptions},
            process_migrate::process_migrate,
        },
        domains::process_domains,
        flags::process_flags,
        gresiq::process_gresiq,
        mail::process::process_mail,
        onboarding::process_onboarding,
        private_file,
        project::{crud_create::process_project_init, process::process_project},
        run::process_run,
        storage::process_storage,
        tenant::process::process_tenant,
    },
    smbcloud_network::environment::Environment,
    std::{fs::create_dir_all, str::FromStr},
    tracing::subscriber::set_global_default,
    tracing_bunyan_formatter::{BunyanFormattingLayer, JsonStorageLayer},
    tracing_subscriber::{filter::LevelFilter, prelude::*, EnvFilter},
};

fn setup_logging(env: Environment, level: Option<EnvFilter>) -> Result<()> {
    let home = home::home_dir().ok_or_else(|| anyhow!("Could not find home directory."))?;
    let log_dir = home.join(env.smb_dir());
    create_dir_all(&log_dir)?;
    let file = private_file::create(&log_dir.join("smbcloud-cli.log"))?;

    let env_filter = if let Some(filter) = level {
        filter
    } else {
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("trace"))
    };

    let formatting_layer = BunyanFormattingLayer::new("smb".into(), file);
    let level_filter = LevelFilter::from_str(&env_filter.to_string())?;

    let subscriber = tracing_subscriber::registry()
        .with(formatting_layer.with_filter(level_filter))
        .with(JsonStorageLayer);

    set_global_default(subscriber).expect("Failed to set global default subscriber");

    Ok(())
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let environment = cli.environment;
    // Resolve CI / non-interactive mode once, before any command can prompt.
    smbcloud_cli::ci::set_ci(smbcloud_cli::ci::resolve(cli.ci));

    // Resolve the interface (headless / TUI / MCP) once, before dispatch.
    let interface = match smbcloud_cli::interface::resolve(cli.tui, cli.mcp) {
        Ok(interface) => interface,
        Err(e) => {
            eprintln!(
                "{} {}",
                style("✘".to_string()).for_stderr().red(),
                style(e).red()
            );
            std::process::exit(1);
        }
    };
    smbcloud_cli::interface::set_interface(interface);

    let agent_args = match cli.agent_args() {
        Ok(agent_args) => agent_args,
        Err(message) => {
            eprintln!(
                "{} {}",
                style("✘".to_string()).for_stderr().red(),
                style(message).red()
            );
            std::process::exit(1);
        }
    };
    if let Err(e) = choose_account(&cli).await {
        eprintln!(
            "{} {}",
            style("✘".to_string()).for_stderr().red(),
            style(e).red()
        );
        std::process::exit(1);
    }

    if let Some(args) = agent_args {
        match run_agent(cli.environment, args).await {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!(
                    "{} {}",
                    style("✘".to_string()).for_stderr().red(),
                    style(format!("{e:#}")).red()
                );
                std::process::exit(1);
            }
        }
    }

    // MCP mode runs a stdio server instead of a one-shot command. It implies
    // non-interactive, and all diagnostics must go to stderr so the stdout
    // JSON-RPC stream stays clean.
    if smbcloud_cli::interface::is_mcp() {
        smbcloud_cli::ci::set_ci(true);
        match run_mcp(cli).await {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!(
                    "{} {}",
                    style("✘".to_string()).for_stderr().red(),
                    style(e).red()
                );
                std::process::exit(1);
            }
        }
    }

    match run(cli).await {
        Ok(result) => {
            result.stop_and_persist();
            std::process::exit(0);
        }
        Err(e) => {
            let message = match explain_refusal(environment, &e).await {
                Some(message) => message,
                None => e.to_string(),
            };
            println!(
                "\n{} {}",
                style("✘".to_string()).for_stderr().red(),
                style(message).red()
            );
            std::process::exit(1);
        }
    }
}

/// Apply `--account` or `SMB_ACCOUNT`, before anything reads a token.
async fn choose_account(cli: &Cli) -> Result<()> {
    let Some(name) = cli.account.as_deref() else {
        if let Ok(value) = std::env::var(account_context::SESSION_ENV) {
            let id = value
                .parse()
                .map_err(|_| anyhow!("{} is not an account id.", account_context::SESSION_ENV))?;
            account_context::name_session(id);
        }
        return Ok(());
    };
    match cli.account_use() {
        AccountUse::None => return Ok(()),
        AccountUse::Refused => {
            return Err(anyhow!(
                "This command does not take --account. Leave it out, or unset SMB_ACCOUNT."
            ))
        }
        AccountUse::ActsOrDeployToken => account_context::refuse_deploy_token()?,
        AccountUse::Acts => {}
    }
    account_context::name_account(cli.environment, name).await
}

/// The smbCloud agent: setup, the model list, the ACP server or the terminal UI.
///
/// `setup_logging` is skipped on purpose. The agent starts `smb --mcp` as a child,
/// which truncates the shared log file, so the agent logs to stderr instead.
async fn run_agent(environment: Environment, args: AgentArgs) -> Result<()> {
    if args.setup {
        agent::setup().await
    } else if args.login {
        agent::login().await
    } else if args.list_models {
        agent::list_models(environment).await
    } else if args.acp {
        smbcloud_cli::ci::set_ci(true);
        agent::serve_acp(environment, args.yolo).await
    } else {
        agent::run_tui(environment, args.yolo).await
    }
}

/// Run the MCP stdio server. Sets up file logging (never stdout, which is the
/// JSON-RPC channel) and hands off to the server loop. The global internet
/// check is skipped here — the server starts regardless, and individual tool
/// calls surface their own network errors.
async fn run_mcp(cli: Cli) -> Result<()> {
    if let Some(user_filter) = &cli.log_level {
        let filter = EnvFilter::from_str(user_filter)
            .map_err(|_| anyhow!("Invalid log level: {:?}.", cli.log_level))?;
        setup_logging(cli.environment, Some(filter))?;
    } else {
        setup_logging(cli.environment, None)?;
    }
    smbcloud_cli::mcp::serve(cli.environment, cli.mcp_scope).await
}

async fn run(cli: Cli) -> Result<CommandResult> {
    // println!("Environment: {}", cli.environment);

    let log_level_error: Result<CommandResult> = Err(anyhow!(
        "Invalid log level: {:?}.\n Valid levels are: trace, debug, info, warn, and error.",
        cli.log_level
    ));

    if let Some(user_filter) = cli.log_level {
        let filter = match EnvFilter::from_str(&user_filter) {
            Ok(filter) => filter,
            Err(_) => return log_level_error,
        };
        setup_logging(cli.environment, Some(filter))?;
    } else {
        setup_logging(cli.environment, None)?;
    }

    // Bare `smb` with no subcommand prints help and exits cleanly. Deploy is a
    // deliberate action, so we don't want to run it implicitly — and winget's
    // installer validation launches the exe with no arguments and treats a
    // non-zero exit as a failure, which an implicit deploy (no config, no
    // login, no network) would always trigger.
    if cli.command.is_none() {
        Cli::command().print_help()?;
        println!();
        std::process::exit(0);
    }

    match cli.command {
        Some(Commands::Me {}) => process_me(cli.environment).await,
        Some(Commands::Init {}) => process_project_init(cli.environment, true).await,
        Some(Commands::Deploy {
            project,
            all,
            dry_run,
            prebuilt,
        }) => {
            let options = DeployOptions { dry_run, prebuilt };
            if all {
                process_deploy_all(cli.environment, options).await
            } else {
                process_deploy(cli.environment, project, options).await
            }
        }
        Some(Commands::Account { command }) => process_account(cli.environment, command).await,
        Some(Commands::Login {}) => process_login(cli.environment, None).await,
        Some(Commands::Logout { user }) => process_logout(cli.environment, user).await,
        Some(Commands::Switch { email }) => process_switch(cli.environment, email).await,
        Some(Commands::Admin {
            command: AdminCommands::Settings { command },
        }) => process_admin_settings(cli.environment, command).await,
        Some(Commands::Crm { command }) => process_crm(cli.environment, command).await,
        Some(Commands::Domains { command }) => process_domains(cli.environment, command).await,
        Some(Commands::Analytics { command }) => process_analytics(cli.environment, command).await,
        Some(Commands::Flags { command }) => process_flags(cli.environment, command).await,
        Some(Commands::Gresiq { command }) => process_gresiq(cli.environment, command).await,
        Some(Commands::Storage { command }) => process_storage(cli.environment, command).await,
        Some(Commands::Mail { command }) => process_mail(cli.environment, command).await,
        Some(Commands::Auth { command }) => process_cloud_auth(cli.environment, command).await,
        Some(Commands::Onboarding { command }) => {
            process_onboarding(cli.environment, command).await
        }
        Some(Commands::Project { command }) => process_project(cli.environment, command).await,
        Some(Commands::Run { command }) => process_run(cli.environment, command).await,
        Some(Commands::Tenant { command }) => process_tenant(cli.environment, command).await,
        Some(Commands::ControlKit { command }) => process_controlkit(command).await,
        Some(Commands::Migrate {}) => process_migrate(cli.environment).await,
        Some(Commands::Env { command }) => process_env(cli.environment, command).await,
        Some(Commands::Agent(_)) => unreachable!("handled in main: the agent has no spinner"),
        None => unreachable!("handled above: bare invocation prints help and exits"),
    }
}
