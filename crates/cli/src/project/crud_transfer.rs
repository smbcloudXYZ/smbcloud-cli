use crate::client;
use crate::token::get_smb_token::get_smb_token;
use crate::{
    account::lib::is_logged_in,
    cli::CommandResult,
    ui::{fail_message, fail_symbol, prompt::confirm, succeed_message, succeed_symbol},
};
use anyhow::{anyhow, Result};
use smbcloud_network::environment::Environment;
use smbcloud_networking_project::{
    crud_project_read::get_project, crud_project_transfer::transfer_project,
};
use spinners::Spinner;

pub async fn process_project_transfer(
    env: Environment,
    id: String,
    tenant_id: i32,
    yes: bool,
) -> Result<CommandResult> {
    if !is_logged_in(env) {
        return Err(anyhow!(fail_message("Please log in with `smb init`.")));
    }

    let access_token = get_smb_token(env)?;
    let project = get_project(env, client(), access_token.clone(), id.clone()).await?;

    let confirmed = yes
        || confirm(
            &format!(
                "Move project #{} ({}) and everything under it to tenant #{tenant_id}? Members of the current tenant lose access.",
                project.id, project.name
            ),
            false,
        )?;

    let spinner = Spinner::new(
        spinners::Spinners::SimpleDotsScrolling,
        succeed_message("Transferring project"),
    );

    if !confirmed {
        return Ok(CommandResult {
            spinner,
            symbol: succeed_symbol(),
            msg: succeed_message("Cancelled. Pass --yes to confirm without a prompt."),
        });
    }

    match transfer_project(env, client(), access_token, id, tenant_id).await {
        Ok(_) => Ok(CommandResult {
            spinner,
            symbol: succeed_symbol(),
            msg: succeed_message("Done. Project has been transferred."),
        }),
        Err(e) => Ok(CommandResult {
            spinner,
            symbol: fail_symbol(),
            msg: fail_message(&e.to_string()),
        }),
    }
}
