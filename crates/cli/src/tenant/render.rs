use console::style;
use smbcloud_model::{
    deploy_plan::{DeployPlan, DeployTier},
    payment_method::PaymentMethod,
    tenant::{
        OldOwnerAfter, Tenant, TenantMember, TenantMemberRemoval, TenantMemberToken,
        TenantTransfer, TenantTransferStatus,
    },
};

fn print_heading(title: &str) {
    println!("\n{}", style(title).bold().underlined());
}

fn print_field(label: &str, value: impl AsRef<str>) {
    println!("{} {}", style(format!("{label}:")).cyan(), value.as_ref());
}

pub(crate) fn print_tenants(tenants: &[Tenant]) {
    print_heading("Tenants");

    if tenants.is_empty() {
        println!("No tenants found.");
        return;
    }

    for tenant in tenants {
        let marker = if tenant.current { "*" } else { " " };
        println!(
            "{}#{} {} [{}] slug={} role={} projects={}",
            marker,
            tenant.id,
            style(&tenant.name).bold(),
            tenant.kind,
            tenant.slug,
            tenant.role,
            tenant.projects_count
        );
    }
}

pub(crate) fn print_tenant_detail(tenant: &Tenant) {
    print_heading("Tenant");
    print_field("ID", tenant.id.to_string());
    print_field("Name", &tenant.name);
    print_field("Slug", &tenant.slug);
    print_field("Kind", tenant.kind.to_string());
    print_field("Your role", tenant.role.to_string());
    print_field("Projects", tenant.projects_count.to_string());
    if !tenant.incubated_services.is_empty() {
        print_field("Incubated services", tenant.incubated_services.join(", "));
    }
    if let Some(default_project) = &tenant.default_project {
        print_field(
            "Default project",
            format!("#{} {}", default_project.id, default_project.name),
        );
    }
    print_field("Created at", tenant.created_at.to_rfc3339());
}

pub(crate) fn print_members(members: &[TenantMember]) {
    print_heading("Members");

    for member in members {
        let you = if member.is_you { " (you)" } else { "" };
        println!(
            "#{} {} role={}{you}",
            member.user_id,
            style(&member.email).bold(),
            member.role
        );
    }
}

pub(crate) fn print_member_removal(removal: &TenantMemberRemoval) {
    print_heading("What removal changes");

    if removal.projects.is_empty() {
        println!("No projects change owner.");
    } else {
        println!("These projects move to another owner:");
        for project in &removal.projects {
            println!("  #{} {}", project.id, project.name);
        }
    }
    if removal.projects.iter().any(|project| project.ssh_deploys) {
        println!(
            "{}",
            style("Some of them deploy to a server from CI. Add the new owner's SSH key to the server, or those deploys fail.").yellow()
        );
    }
    print_tokens("CI tokens they created keep working", &removal.ci_tokens);
    print_tokens(
        "Deploy tokens they created keep working",
        &removal.deploy_tokens,
    );
    if !removal.mailboxes.is_empty() {
        print_field("Mailboxes that stay theirs", removal.mailboxes.join(", "));
    }
}

fn print_tokens(label: &str, tokens: &[TenantMemberToken]) {
    if tokens.is_empty() {
        return;
    }
    let names: Vec<&str> = tokens.iter().map(|token| token.name.as_str()).collect();
    print_field(label, names.join(", "));
}

pub(crate) fn print_transfer(transfer: &TenantTransfer) {
    print_heading("Transfer");
    print_field(
        "Tenant",
        format!("#{} {}", transfer.tenant_id, transfer.tenant_name),
    );
    print_field("From", &transfer.from_email);
    print_field("To", &transfer.to_email);
    print_field("Status", transfer.status.to_string());
    print_field(
        "Current owner afterwards",
        match transfer.old_owner_after {
            OldOwnerAfter::Member => "stays as a member",
            OldOwnerAfter::Removed => "leaves the tenant",
        },
    );
    print_field("Offer ends", transfer.expires_at.to_rfc3339());
    if let Some(next) = next_transfer_step(transfer) {
        println!("\n{next}");
    }
}

/// What the person looking at an open transfer does next.
fn next_transfer_step(transfer: &TenantTransfer) -> Option<String> {
    let id = transfer.tenant_id;
    match (transfer.status, transfer.is_recipient) {
        (TenantTransferStatus::Pending, true) => Some(format!(
            "Accept it with `smb tenant transfer accept --id {id}`."
        )),
        (TenantTransferStatus::Accepted, true) => Some(format!(
            "Completing it moves billing to you. If the tenant is billed, first add a payment \
             method at https://console.smbcloud.xyz/settings/transfer?team={id}, then run \
             `smb tenant transfer complete --id {id} --yes`."
        )),
        (TenantTransferStatus::Pending, false) => {
            Some("Waiting for the new owner to accept.".to_string())
        }
        (TenantTransferStatus::Accepted, false) => {
            Some("Waiting for the new owner to complete it.".to_string())
        }
        _ => None,
    }
}

pub(crate) fn print_transfer_offers(offers: &[TenantTransfer]) {
    print_heading("Offered to you");

    if offers.is_empty() {
        println!("No tenants are offered to you.");
        return;
    }

    for offer in offers {
        println!(
            "#{} {} from {} status={}",
            offer.tenant_id,
            style(&offer.tenant_name).bold(),
            offer.from_email,
            offer.status
        );
    }
}

pub(crate) fn print_deploy_plan(plan: &DeployPlan) {
    print_heading("Deploy plan");
    print_field("Plan", plan.tier.to_string());
    let limit = plan
        .app_limit
        .map_or("unlimited".to_string(), |limit| limit.to_string());
    print_field("Apps", format!("{} of {limit}", plan.apps_used));
    print_field("Managed sites", yes_no(plan.hosted_sites));
    print_field("Custom domains", yes_no(plan.custom_domains));
    if plan.tier == DeployTier::Hobby {
        print_field(
            "Payment method",
            if plan.payment_method_on_file {
                "saved"
            } else {
                "none saved (a saved method turns on managed sites)"
            },
        );
    }
    if let Some(status) = &plan.subscription_status {
        print_field("Subscription", status);
    }
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "included"
    } else {
        "not included"
    }
}

pub(crate) fn print_payment_methods(methods: &[PaymentMethod]) {
    print_heading("Payment methods");

    if methods.is_empty() {
        println!("No payment methods.");
        return;
    }

    for method in methods {
        let marker = if method.is_default { "*" } else { " " };
        println!(
            "{}{} {} {}",
            marker,
            method.id,
            style(&method.kind).bold(),
            describe_payment_method(method)
        );
    }
    println!("\n* default. Add a payment method from Account > Billing in the web console.");
}

fn describe_payment_method(method: &PaymentMethod) -> String {
    match (&method.brand, &method.last4) {
        (Some(brand), Some(last4)) => {
            let expiry = match (method.exp_month, method.exp_year) {
                (Some(month), Some(year)) => format!(" exp {month:02}/{year}"),
                _ => String::new(),
            };
            format!("{brand} ending {last4}{expiry}")
        }
        _ => method.email.clone().unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn method(brand: Option<&str>, last4: Option<&str>, email: Option<&str>) -> PaymentMethod {
        PaymentMethod {
            id: "pm_1".into(),
            kind: "card".into(),
            is_default: false,
            brand: brand.map(Into::into),
            last4: last4.map(Into::into),
            exp_month: Some(4),
            exp_year: Some(2030),
            email: email.map(Into::into),
        }
    }

    #[test]
    fn describes_a_card_with_expiry() {
        assert_eq!(
            describe_payment_method(&method(Some("visa"), Some("4242"), None)),
            "visa ending 4242 exp 04/2030"
        );
    }

    #[test]
    fn describes_paypal_and_link_by_email() {
        assert_eq!(
            describe_payment_method(&method(None, None, Some("a@example.com"))),
            "a@example.com"
        );
    }
}
