pub mod constants;
pub mod smb_client;

use {
    crate::smb_client::SmbClient, smbcloud_network::environment::Environment,
    url_builder::URLBuilder,
};

/// Starts a URL with the client's credentials in the query string.
pub fn smb_base_url_builder(env: Environment, client: (&SmbClient, &str)) -> URLBuilder {
    let mut url_builder = URLBuilder::new();
    url_builder
        .set_protocol(&env.api_protocol())
        .set_host(&env.api_host());
    add_client_params(&mut url_builder, client.0.id(), client.1);
    url_builder
}

/// Adds `client_id`, and `client_secret` unless it is empty. A public client has
/// no secret to send.
pub fn add_client_params(url_builder: &mut URLBuilder, client_id: &str, client_secret: &str) {
    url_builder.add_param("client_id", client_id);
    if !client_secret.is_empty() {
        url_builder.add_param("client_secret", client_secret);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(secret: &str) -> String {
        let mut url_builder =
            smb_base_url_builder(Environment::Production, (&SmbClient::Cli, secret));
        url_builder.add_route("v1/me");
        url_builder.build()
    }

    #[test]
    fn a_secret_is_sent() {
        let url = url("secret");
        assert!(url.contains("client_id=cli"), "{url}");
        assert!(url.contains("client_secret=secret"), "{url}");
    }

    #[test]
    fn an_empty_secret_is_left_out() {
        let url = url("");
        assert!(url.contains("client_id=cli"), "{url}");
        assert!(!url.contains("client_secret"), "{url}");
    }
}
