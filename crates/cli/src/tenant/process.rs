use crate::{
    cli::CommandResult,
    client,
    tenant::{
        cli::{Commands, MemberCommands, TransferCommands},
        render::{
            print_deploy_plan, print_member_removal, print_members, print_payment_methods,
            print_tenant_detail, print_tenants, print_transfer, print_transfer_offers,
        },
        tenant_client::{
            act_on_transfer, create_tenant, delete_payment_method, delete_tenant, get_deploy_plan,
            get_member_removal, get_members, get_payment_methods, get_tenant, get_tenants,
            get_transfer, get_transfer_offers, open_billing_portal, remove_member,
            set_default_payment_method, set_member_role, start_deploy_checkout, start_transfer,
            update_tenant, TransferAction,
        },
    },
    token::get_smb_token::get_smb_token,
    ui::{
        fail_message, fail_symbol,
        prompt::{confirm_delete, confirm_delete_double},
        succeed_message, succeed_symbol,
    },
};
use anyhow::{anyhow, Result};
use smbcloud_model::tenant::{
    OldOwnerAfter, TenantCreate, TenantKind, TenantRole, TenantTransferStatus, TenantUpdate,
};
use smbcloud_network::environment::Environment;
use spinners::Spinner;

pub async fn process_tenant(env: Environment, commands: Commands) -> Result<CommandResult> {
    match commands {
        Commands::List {} => process_tenant_list(env).await,
        Commands::Show { id } => process_tenant_show(env, id).await,
        Commands::New { name } => process_tenant_new(env, name).await,
        Commands::Update { id, name } => process_tenant_update(env, id, name).await,
        Commands::Delete { id } => process_tenant_delete(env, id).await,
        Commands::Members { command } => process_members(env, command).await,
        Commands::Transfer { command } => process_transfer(env, command).await,
        Commands::PaymentMethods { id } => process_payment_methods(env, id).await,
        Commands::PaymentMethodDefault { id, method } => {
            process_payment_method_default(env, id, method).await
        }
        Commands::PaymentMethodRemove { id, method } => {
            process_payment_method_remove(env, id, method).await
        }
        Commands::DeployPlan { id } => process_deploy_plan(env, id).await,
        Commands::DeployUpgrade { id, plan } => process_deploy_upgrade(env, id, plan).await,
        Commands::Billing { id } => process_billing(env, id).await,
        Commands::Use { id } => process_tenant_use(env, id).await,
    }
}

async fn process_members(env: Environment, command: MemberCommands) -> Result<CommandResult> {
    match command {
        MemberCommands::List { id } => process_member_list(env, id).await,
        MemberCommands::SetRole { id, user, role } => {
            process_member_set_role(env, id, user, role).await
        }
        MemberCommands::Remove { id, user, yes } => process_member_remove(env, id, user, yes).await,
    }
}

async fn process_member_list(env: Environment, id: String) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let mut spinner = loading_spinner("Loading members");

    let members = get_members(env, client(), access_token, tenant_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    print_members(&members);

    Ok(done_result("Done."))
}

async fn process_member_set_role(
    env: Environment,
    id: String,
    user: String,
    role: String,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let user_id = normalize_required("User id", user)?;
    let role: TenantRole = role.parse().map_err(api_error)?;
    let mut spinner = loading_spinner("Changing role");

    let member = set_member_role(env, client(), access_token, tenant_id, user_id, role)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Changed."));
    Ok(done_result(&format!(
        "{} is now {}.",
        member.email, member.role
    )))
}

async fn process_member_remove(
    env: Environment,
    id: String,
    user: String,
    yes: bool,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let user_id = normalize_required("User id", user)?;
    let mut spinner = loading_spinner("Checking what removal changes");

    let removal = get_member_removal(
        env,
        client(),
        access_token.clone(),
        tenant_id.clone(),
        user_id.clone(),
    )
    .await
    .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    print_member_removal(&removal);

    if !yes {
        return Err(anyhow!("Nothing was changed. Pass --yes to remove them."));
    }

    let mut spinner = loading_spinner("Removing member");
    remove_member(env, client(), access_token, tenant_id, user_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Removed."));
    Ok(done_result("Member removed."))
}

async fn process_transfer(env: Environment, command: TransferCommands) -> Result<CommandResult> {
    match command {
        TransferCommands::List {} => process_transfer_list(env).await,
        TransferCommands::Start {
            id,
            email,
            old_owner,
        } => process_transfer_start(env, id, email, old_owner).await,
        TransferCommands::Show { id } => process_transfer_show(env, id).await,
        TransferCommands::Accept { id } => {
            process_transfer_action(env, id, TransferAction::Accept).await
        }
        TransferCommands::Complete { id, yes } => process_transfer_complete(env, id, yes).await,
        TransferCommands::Cancel { id } => {
            process_transfer_action(env, id, TransferAction::Cancel).await
        }
    }
}

async fn process_transfer_list(env: Environment) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let mut spinner = loading_spinner("Loading offers");

    let offers = get_transfer_offers(env, client(), access_token)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    print_transfer_offers(&offers);

    Ok(done_result("Done."))
}

async fn process_transfer_start(
    env: Environment,
    id: String,
    email: String,
    old_owner: String,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let email = normalize_required("Email", email)?;
    let old_owner_after: OldOwnerAfter = old_owner.parse().map_err(api_error)?;
    let mut spinner = loading_spinner("Offering the tenant");

    let transfer = start_transfer(
        env,
        client(),
        access_token,
        tenant_id,
        email,
        old_owner_after,
    )
    .await
    .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Offered."));
    print_transfer(&transfer);

    Ok(done_result("They have been emailed."))
}

async fn process_transfer_show(env: Environment, id: String) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let mut spinner = loading_spinner("Loading transfer");

    let transfer = get_transfer(env, client(), access_token, tenant_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    print_transfer(&transfer);

    Ok(done_result("Done."))
}

async fn process_transfer_complete(
    env: Environment,
    id: String,
    yes: bool,
) -> Result<CommandResult> {
    if yes {
        return process_transfer_action(env, id, TransferAction::Complete).await;
    }

    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let transfer = get_transfer(env, client(), access_token, tenant_id)
        .await
        .map_err(api_error)?;
    print_transfer(&transfer);

    Err(anyhow!("Nothing was changed. Pass --yes to complete it."))
}

async fn process_transfer_action(
    env: Environment,
    id: String,
    action: TransferAction,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let mut spinner = loading_spinner("Updating transfer");

    let transfer = act_on_transfer(env, client(), access_token, tenant_id, action)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Updated."));
    print_transfer(&transfer);

    Ok(done_result(match transfer.status {
        TenantTransferStatus::Accepted => "You are now an owner.",
        TenantTransferStatus::Completed => "The tenant is yours.",
        _ => "Transfer called off.",
    }))
}

async fn process_deploy_plan(env: Environment, id: String) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let mut spinner = loading_spinner("Loading Deploy plan");

    let plan = get_deploy_plan(env, client(), access_token, tenant_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    print_deploy_plan(&plan);

    Ok(done_result("Done."))
}

async fn process_deploy_upgrade(
    env: Environment,
    id: String,
    plan: String,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let mut spinner = loading_spinner("Starting checkout");

    let checkout = start_deploy_checkout(env, client(), access_token, tenant_id, plan)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Checkout ready."));
    println!("{}", checkout.url);

    Ok(done_result(
        "Open the link to finish. The first 14 days are free.",
    ))
}

async fn process_billing(env: Environment, id: String) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let mut spinner = loading_spinner("Opening billing portal");

    let portal = open_billing_portal(env, client(), access_token, tenant_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Billing portal ready."));
    println!("{}", portal.url);

    Ok(done_result(
        "Open the link to manage plans, invoices and cancellation.",
    ))
}

async fn process_payment_methods(env: Environment, id: String) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let mut spinner = loading_spinner("Loading payment methods");

    let methods = get_payment_methods(env, client(), access_token, tenant_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    print_payment_methods(&methods);

    Ok(done_result(if methods.is_empty() {
        "No payment methods. Add one from Account > Billing in the web console."
    } else {
        "Done."
    }))
}

async fn process_payment_method_default(
    env: Environment,
    id: String,
    method: String,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let method_id = normalize_required("Payment method id", method)?;
    let mut spinner = loading_spinner("Updating default payment method");

    set_default_payment_method(env, client(), access_token, tenant_id, method_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Updated."));
    Ok(done_result("Default payment method updated."))
}

async fn process_payment_method_remove(
    env: Environment,
    id: String,
    method: String,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let method_id = normalize_required("Payment method id", method)?;

    let confirmed = confirm_delete(
        "Payment method removal",
        &format!("Remove payment method {method_id} from this tenant?"),
    )?;
    if !confirmed {
        return Ok(done_result("Cancelled."));
    }

    let mut spinner = loading_spinner("Removing payment method");
    delete_payment_method(env, client(), access_token, tenant_id, method_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Removed."));
    Ok(done_result("Payment method removed."))
}

async fn process_tenant_list(env: Environment) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let mut spinner = loading_spinner("Loading tenants");

    let tenants = get_tenants(env, client(), access_token)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    print_tenants(&tenants);

    Ok(done_result(if tenants.is_empty() {
        "No tenants found."
    } else {
        "Done."
    }))
}

async fn process_tenant_show(env: Environment, id: String) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let mut spinner = loading_spinner("Loading tenant");

    let tenant = get_tenant(env, client(), access_token, tenant_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    print_tenant_detail(&tenant);

    Ok(done_result("Done."))
}

async fn process_tenant_new(env: Environment, name: String) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant = TenantCreate {
        name: normalize_required("name", name)?,
    };
    let mut spinner = loading_spinner("Creating tenant");

    let tenant = create_tenant(env, client(), access_token, tenant)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Created."));
    print_tenant_detail(&tenant);

    Ok(done_result("Tenant created."))
}

async fn process_tenant_update(
    env: Environment,
    id: String,
    name: String,
) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let update = TenantUpdate {
        name: normalize_optional(Some(name)),
    };

    if update.is_empty() {
        return Err(anyhow!("Specify `--name`."));
    }

    let mut spinner = loading_spinner("Updating tenant");
    let tenant = update_tenant(env, client(), access_token, tenant_id, update)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Updated."));
    print_tenant_detail(&tenant);

    Ok(done_result("Tenant updated."))
}

async fn process_tenant_delete(env: Environment, id: String) -> Result<CommandResult> {
    let tenant_id = normalize_required("Tenant id", id)?;
    let access_token = get_smb_token(env)?;

    let tenant = get_tenant(env, client(), access_token.clone(), tenant_id.clone())
        .await
        .map_err(api_error)?;

    // The personal tenant is bootstrapped on signup and isn't a
    // user-manageable resource — mirror the API-side guard client-side so
    // the failure is immediate instead of after two confirmation prompts.
    if matches!(tenant.kind, TenantKind::Personal) {
        return Err(anyhow!("The personal tenant can't be deleted."));
    }

    let warning = format!(
        "This permanently deletes \"{}\" and everything it owns — {} project(s), plus its auth apps, mail apps, and domains.",
        tenant.name, tenant.projects_count
    );
    let confirmed = confirm_delete_double(
        "Tenant deletion confirmation",
        &warning,
        &tenant.slug,
        "delete my tenant",
    )?;

    if !confirmed {
        return Ok(done_result("Cancelled."));
    }

    let spinner = loading_spinner("Deleting tenant");

    match delete_tenant(env, client(), access_token, tenant_id).await {
        Ok(()) => Ok(CommandResult {
            spinner,
            symbol: succeed_symbol(),
            msg: succeed_message("Done. Tenant has been deleted."),
        }),
        Err(error) => Ok(CommandResult {
            spinner,
            symbol: fail_symbol(),
            msg: fail_message(&error.to_string()),
        }),
    }
}

async fn process_tenant_use(env: Environment, id: String) -> Result<CommandResult> {
    let access_token = get_smb_token(env)?;
    let tenant_id = normalize_required("Tenant id", id)?;
    let mut spinner = loading_spinner("Loading tenant");

    let tenant = get_tenant(env, client(), access_token, tenant_id)
        .await
        .map_err(api_error)?;

    spinner.stop_and_persist(&succeed_symbol(), succeed_message("Loaded."));
    let name = tenant.name.clone();
    let tenant_id = tenant.id;
    let had_project_in_scope = crate::session_config::current_project_id(env)
        .ok()
        .flatten()
        .is_some();
    let updated = crate::session_config::set_current_tenant(env, tenant)?;
    if had_project_in_scope && updated.current_project.is_none() {
        println!(
            "{}",
            crate::ui::description(
                "The previously selected project belonged to a different tenant, so it was cleared — run `smb project use --id <project-id>` to pick one in this tenant."
            )
        );
    }

    Ok(done_result(&format!(
        "Now using tenant \"{name}\" (#{tenant_id})."
    )))
}

fn loading_spinner(message: &str) -> Spinner {
    Spinner::new(
        spinners::Spinners::SimpleDotsScrolling,
        succeed_message(message),
    )
}

fn done_result(message: &str) -> CommandResult {
    CommandResult {
        spinner: loading_spinner("Done"),
        symbol: succeed_symbol(),
        msg: succeed_message(message),
    }
}

fn normalize_required(label: &str, value: String) -> Result<String> {
    let normalized_value = value.trim().to_string();
    if normalized_value.is_empty() {
        return Err(anyhow!("{} cannot be empty.", label));
    }
    Ok(normalized_value)
}

fn normalize_optional(value: Option<String>) -> Option<String> {
    value.and_then(|value| {
        let normalized_value = value.trim().to_string();
        if normalized_value.is_empty() {
            None
        } else {
            Some(normalized_value)
        }
    })
}

fn api_error(error: impl std::fmt::Display) -> anyhow::Error {
    anyhow!(error.to_string())
}
