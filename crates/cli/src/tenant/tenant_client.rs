use crate::tenant::{
    request::request_empty,
    url_builder::{
        build_billing_portal_url, build_deploy_checkout_url, build_deploy_plan_url,
        build_member_removal_url, build_member_url, build_members_url,
        build_payment_method_default_url, build_payment_method_url, build_payment_methods_url,
        build_tenant_url, build_tenants_url, build_transfer_offers_url, build_transfer_url,
    },
};
use reqwest::Client;
use serde::Serialize;
use smbcloud_model::{
    deploy_plan::{BillingUrl, DeployPlan},
    error_codes::ErrorResponse,
    payment_method::{PaymentMethod, PaymentMethodList, PaymentMethodRef},
    tenant::{
        OldOwnerAfter, Tenant, TenantCreate, TenantMember, TenantMemberRemoval, TenantRole,
        TenantTransfer, TenantUpdate,
    },
};
use smbcloud_network::{environment::Environment, network::request};
use smbcloud_networking::{constants::SMB_USER_AGENT, smb_client::SmbClient};

#[derive(Serialize)]
struct TenantEnvelope<T> {
    tenant: T,
}

pub async fn get_tenants(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
) -> Result<Vec<Tenant>, ErrorResponse> {
    let builder = Client::new()
        .get(build_tenants_url(env, client))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn get_tenant(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
) -> Result<Tenant, ErrorResponse> {
    let builder = Client::new()
        .get(build_tenant_url(env, client, &tenant_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn create_tenant(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant: TenantCreate,
) -> Result<Tenant, ErrorResponse> {
    let builder = Client::new()
        .post(build_tenants_url(env, client))
        .json(&TenantEnvelope { tenant })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn update_tenant(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
    tenant: TenantUpdate,
) -> Result<Tenant, ErrorResponse> {
    let builder = Client::new()
        .patch(build_tenant_url(env, client, &tenant_id))
        .json(&TenantEnvelope { tenant })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn delete_tenant(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
) -> Result<(), ErrorResponse> {
    let builder = Client::new()
        .delete(build_tenant_url(env, client, &tenant_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request_empty(builder).await
}

pub async fn get_members(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
) -> Result<Vec<TenantMember>, ErrorResponse> {
    let builder = Client::new()
        .get(build_members_url(env, client, &tenant_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

#[derive(Serialize)]
struct MemberRoleBody {
    role: TenantRole,
}

pub async fn set_member_role(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
    user_id: String,
    role: TenantRole,
) -> Result<TenantMember, ErrorResponse> {
    let builder = Client::new()
        .patch(build_member_url(env, client, &tenant_id, &user_id))
        .json(&MemberRoleBody { role })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

/// What `remove_member` would change, without changing it.
pub async fn get_member_removal(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
    user_id: String,
) -> Result<TenantMemberRemoval, ErrorResponse> {
    let builder = Client::new()
        .get(build_member_removal_url(env, client, &tenant_id, &user_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

/// Removes a member, or leaves the tenant when the user is the signed-in one.
pub async fn remove_member(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
    user_id: String,
) -> Result<(), ErrorResponse> {
    let builder = Client::new()
        .delete(build_member_url(env, client, &tenant_id, &user_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request_empty(builder).await
}

pub async fn get_payment_methods(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
) -> Result<Vec<PaymentMethod>, ErrorResponse> {
    let builder = Client::new()
        .get(build_payment_methods_url(env, client, &tenant_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    let list: PaymentMethodList = request(builder).await?;
    Ok(list.payment_methods)
}

pub async fn set_default_payment_method(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
    payment_method_id: String,
) -> Result<PaymentMethodRef, ErrorResponse> {
    let builder = Client::new()
        .post(build_payment_method_default_url(
            env,
            client,
            &tenant_id,
            &payment_method_id,
        ))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

/// The transfers offered to the signed-in user.
pub async fn get_transfer_offers(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
) -> Result<Vec<TenantTransfer>, ErrorResponse> {
    let builder = Client::new()
        .get(build_transfer_offers_url(env, client))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

/// The open transfer of a tenant.
pub async fn get_transfer(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
) -> Result<TenantTransfer, ErrorResponse> {
    let builder = Client::new()
        .get(build_transfer_url(env, client, &tenant_id, None))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

#[derive(Serialize)]
struct TransferOfferBody {
    email: String,
    old_owner_after: OldOwnerAfter,
}

pub async fn start_transfer(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
    email: String,
    old_owner_after: OldOwnerAfter,
) -> Result<TenantTransfer, ErrorResponse> {
    let builder = Client::new()
        .post(build_transfer_url(env, client, &tenant_id, None))
        .json(&TransferOfferBody {
            email,
            old_owner_after,
        })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

/// What can be done to an open transfer.
#[derive(Debug, Clone, Copy)]
pub enum TransferAction {
    Accept,
    Complete,
    Cancel,
}

impl TransferAction {
    fn route(self) -> &'static str {
        match self {
            TransferAction::Accept => "accept",
            TransferAction::Complete => "complete",
            TransferAction::Cancel => "cancel",
        }
    }
}

pub async fn act_on_transfer(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
    action: TransferAction,
) -> Result<TenantTransfer, ErrorResponse> {
    let builder = Client::new()
        .post(build_transfer_url(
            env,
            client,
            &tenant_id,
            Some(action.route()),
        ))
        // Rails answers a POST with no body only when its length is given.
        .body("")
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn delete_payment_method(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
    payment_method_id: String,
) -> Result<PaymentMethodRef, ErrorResponse> {
    let builder = Client::new()
        .delete(build_payment_method_url(
            env,
            client,
            &tenant_id,
            &payment_method_id,
        ))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

pub async fn get_deploy_plan(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
) -> Result<DeployPlan, ErrorResponse> {
    let builder = Client::new()
        .get(build_deploy_plan_url(env, client, &tenant_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

#[derive(Serialize)]
struct DeployCheckoutBody {
    plan: String,
}

/// Starts a Deploy checkout for the tenant and returns the page to open.
pub async fn start_deploy_checkout(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
    plan: String,
) -> Result<BillingUrl, ErrorResponse> {
    let builder = Client::new()
        .post(build_deploy_checkout_url(env, client, &tenant_id))
        .json(&DeployCheckoutBody { plan })
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}

/// Opens a billing portal session for the tenant and returns the page to open.
pub async fn open_billing_portal(
    env: Environment,
    client: (&SmbClient, &str),
    access_token: String,
    tenant_id: String,
) -> Result<BillingUrl, ErrorResponse> {
    let builder = Client::new()
        .post(build_billing_portal_url(env, client, &tenant_id))
        .header("Authorization", access_token)
        .header("User-agent", SMB_USER_AGENT);
    request(builder).await
}
