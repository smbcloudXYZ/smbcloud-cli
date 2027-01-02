pub mod cli;
pub mod forgot;
pub mod lib;
pub mod login;
pub mod logout;
pub mod me;
pub mod migrate;
pub mod session;
pub mod signup;
pub mod switch;

use self::{cli::Commands, forgot::process_forgot, login::process_login, signup::process_signup};
use crate::{cli::CommandResult, project_accounts::process_projects};
use anyhow::Result;
use logout::process_logout;
use smbcloud_network::environment::Environment;
use switch::{process_list, process_switch};

pub async fn process_account(env: Environment, commands: Commands) -> Result<CommandResult> {
    match commands {
        Commands::Signup {} => process_signup(env).await,
        Commands::Login {} => process_login(env, None).await,
        Commands::Logout { user } => process_logout(env, user).await,
        Commands::Switch { email } => process_switch(env, email).await,
        Commands::List {} => process_list(env).await,
        Commands::Forgot {} => process_forgot(env).await,
        Commands::Projects { forget } => process_projects(env, forget),
    }
}
