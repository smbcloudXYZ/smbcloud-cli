use {
    smbcloud_network::environment::Environment,
    smbcloud_networking::{smb_base_url_builder, smb_client::SmbClient},
};

pub(crate) fn build_tenants_url(env: Environment, client: (&SmbClient, &str)) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/tenants");
    url_builder.build()
}

pub(crate) fn build_tenant_url(
    env: Environment,
    client: (&SmbClient, &str),
    tenant_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/tenants");
    url_builder.add_route(tenant_id);
    url_builder.build()
}

pub(crate) fn build_payment_methods_url(
    env: Environment,
    client: (&SmbClient, &str),
    tenant_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/tenants");
    url_builder.add_route(tenant_id);
    url_builder.add_route("payment_methods");
    url_builder.build()
}

pub(crate) fn build_payment_method_url(
    env: Environment,
    client: (&SmbClient, &str),
    tenant_id: &str,
    payment_method_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/tenants");
    url_builder.add_route(tenant_id);
    url_builder.add_route("payment_methods");
    url_builder.add_route(payment_method_id);
    url_builder.build()
}

pub(crate) fn build_payment_method_default_url(
    env: Environment,
    client: (&SmbClient, &str),
    tenant_id: &str,
    payment_method_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/tenants");
    url_builder.add_route(tenant_id);
    url_builder.add_route("payment_methods");
    url_builder.add_route(payment_method_id);
    url_builder.add_route("default");
    url_builder.build()
}

pub(crate) fn build_deploy_plan_url(
    env: Environment,
    client: (&SmbClient, &str),
    tenant_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/tenants");
    url_builder.add_route(tenant_id);
    url_builder.add_route("deploy/plan");
    url_builder.build()
}

pub(crate) fn build_deploy_checkout_url(
    env: Environment,
    client: (&SmbClient, &str),
    tenant_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/tenants");
    url_builder.add_route(tenant_id);
    url_builder.add_route("deploy/checkout");
    url_builder.build()
}

pub(crate) fn build_billing_portal_url(
    env: Environment,
    client: (&SmbClient, &str),
    tenant_id: &str,
) -> String {
    let mut url_builder = smb_base_url_builder(env, client);
    url_builder.add_route("v1/tenants");
    url_builder.add_route(tenant_id);
    url_builder.add_route("billing_portal");
    url_builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client() -> (&'static SmbClient, &'static str) {
        (&SmbClient::Cli, "test-secret")
    }

    /// The URL minus its `?client_id=...` query.
    fn path(url: &str) -> &str {
        url.split('?').next().unwrap_or(url)
    }

    #[test]
    fn payment_method_urls_nest_under_the_tenant() {
        let list = build_payment_methods_url(Environment::Production, client(), "7");
        assert!(
            path(&list).ends_with("/v1/tenants/7/payment_methods"),
            "{list}"
        );

        let one = build_payment_method_url(Environment::Production, client(), "7", "pm_1");
        assert!(
            path(&one).ends_with("/v1/tenants/7/payment_methods/pm_1"),
            "{one}"
        );

        let default =
            build_payment_method_default_url(Environment::Production, client(), "7", "pm_1");
        assert!(
            path(&default).ends_with("/v1/tenants/7/payment_methods/pm_1/default"),
            "{default}"
        );
    }

    #[test]
    fn deploy_billing_urls_nest_under_the_tenant() {
        let plan = build_deploy_plan_url(Environment::Production, client(), "7");
        let checkout = build_deploy_checkout_url(Environment::Production, client(), "7");
        let portal = build_billing_portal_url(Environment::Production, client(), "7");

        assert!(path(&plan).ends_with("/v1/tenants/7/deploy/plan"), "{plan}");
        assert!(
            path(&checkout).ends_with("/v1/tenants/7/deploy/checkout"),
            "{checkout}"
        );
        assert!(
            path(&portal).ends_with("/v1/tenants/7/billing_portal"),
            "{portal}"
        );
    }
}
