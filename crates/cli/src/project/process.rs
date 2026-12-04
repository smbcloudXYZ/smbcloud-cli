use crate::{
    cli::CommandResult,
    project::{
        cli::Commands,
        crud_create::process_project_init,
        crud_delete::process_project_delete,
        crud_read::{process_project_list, process_project_show, process_project_use},
        crud_transfer::process_project_transfer,
        crud_update::process_project_update,
        deployment::process_deployment,
    },
};
use anyhow::Result;
use smbcloud_network::environment::Environment;

pub async fn process_project(env: Environment, commands: Commands) -> Result<CommandResult> {
    match commands {
        Commands::New { init } => process_project_init(env, init).await,
        Commands::List {} => process_project_list(env).await,
        Commands::Show { id } => process_project_show(env, id).await,
        Commands::Delete { id } => process_project_delete(env, id).await,
        Commands::Transfer { id, tenant_id, yes } => {
            process_project_transfer(env, id, tenant_id, yes).await
        }
        Commands::Use { id } => process_project_use(env, id).await,
        Commands::Deployment { id } => process_deployment(env, id).await,
        Commands::Update { id } => process_project_update(env, id).await,
    }
}
