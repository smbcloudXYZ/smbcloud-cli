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
}
