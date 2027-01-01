use console::style;
use smbcloud_model::app_auth::{AuthApp, AuthAppClient, SendingDomainStatus};

fn print_heading(title: &str) {
    println!("\n{}", style(title).bold().underlined());
}

fn print_field(label: &str, value: impl AsRef<str>) {
    println!("{} {}", style(format!("{label}:")).cyan(), value.as_ref());
}

fn print_optional_field(label: &str, value: Option<&str>) {
    if let Some(value) = value {
        print_field(label, value);
    }
}

pub(crate) fn print_auth_apps(auth_apps: &[AuthApp]) {
    print_heading("Auth apps");

    if auth_apps.is_empty() {
        println!("No Auth apps found.");
        return;
    }

    for auth_app in auth_apps {
        println!(
            "#{} {} project={}",
            auth_app.id,
            style(&auth_app.name).bold(),
            auth_app
                .project_id
                .map_or_else(|| "-".to_string(), |id| id.to_string())
        );
    }
}

pub(crate) fn print_auth_app_detail(auth_app: &AuthApp, show_secret: bool) {
    print_heading("Auth app");
    print_field("ID", &auth_app.id);
    print_field("Name", &auth_app.name);
    if let Some(project_id) = auth_app.project_id {
        print_field("Project ID", project_id.to_string());
    }
    print_optional_field("Support email", auth_app.support_email.as_deref());
    if let Some(secret) = secret_line(auth_app, show_secret) {
        print_field("Secret", secret);
    }
    print_field("Created at", auth_app.created_at.to_rfc3339());
    print_field("Updated at", auth_app.updated_at.to_rfc3339());
}

fn secret_line(auth_app: &AuthApp, show_secret: bool) -> Option<String> {
    let secret = auth_app.secret.as_deref()?;
    Some(if show_secret {
        secret.to_string()
    } else {
        format!(
            "hidden. To print it: smb auth show --id {} --show-secret",
            auth_app.id
        )
    })
}

pub(crate) fn print_branding(auth_app: &AuthApp) {
    let or_default = |value: &Option<String>| {
        value
            .clone()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "(default)".to_string())
    };

    print_heading("Branding");
    print_field("Name", or_default(&auth_app.brand_display_name));
    print_field("Logo URL", or_default(&auth_app.brand_logo_url));
    print_field("Accent colour", or_default(&auth_app.brand_accent_color));
}

pub(crate) fn print_auth_clients(clients: &[AuthAppClient]) {
    print_heading("OAuth clients");

    if clients.is_empty() {
        println!("No OAuth clients found.");
        return;
    }

    for client in clients {
        println!("{} {}", client.client_id, style(&client.name).bold());
        for redirect_uri in client.redirect_uris.lines() {
            println!("  {}", redirect_uri.trim());
        }
    }
}

/// Only clients with values of their own: they replace the Auth app's on that
/// client's sign-in pages.
pub(crate) fn print_client_branding(clients: &[AuthAppClient]) {
    for client in clients {
        let overrides = client_overrides(client);
        if overrides.is_empty() {
            continue;
        }
        print_heading(&format!(
            "{} ({}) replaces the Auth app's",
            client.name, client.client_id
        ));
        for (label, value) in overrides {
            print_field(label, value);
        }
    }
}

/// After a change: a client left with no values of its own has to be said, or
/// clearing the last one prints nothing.
pub(crate) fn print_saved_client_branding(client: &AuthAppClient) {
    if client_overrides(client).is_empty() {
        println!(
            "{} ({}) has no branding of its own and uses the Auth app's.",
            client.name, client.client_id
        );
    } else {
        print_client_branding(std::slice::from_ref(client));
    }
}

fn client_overrides(client: &AuthAppClient) -> Vec<(&'static str, &str)> {
    [
        ("Name", &client.brand_display_name),
        ("Logo URL", &client.brand_logo_url),
        ("Accent colour", &client.brand_accent_color),
    ]
    .into_iter()
    .filter_map(|(label, value)| {
        value
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(|value| (label, value))
    })
    .collect()
}

pub(crate) fn print_sending_status(status: &SendingDomainStatus) {
    let yes_no = |value: bool| if value { "yes" } else { "no" };

    print_heading("Sending domain");
    print_field("Domain", &status.domain);
    print_field("Records requested", yes_no(status.identity_requested));
    print_field("Verified", yes_no(status.ses_verified));
    print_field("Allowed to send", yes_no(status.domain_allowed));

    if !status.dns_records.is_empty() {
        print_heading("DNS records");
        for record in &status.dns_records {
            println!(
                "{} {} {}",
                record.kind,
                style(&record.name).bold(),
                record.value
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_is_printed_only_when_asked_for() -> Result<(), serde_json::Error> {
        let auth_app: AuthApp = serde_json::from_value(serde_json::json!({
            "id": "app-id",
            "secret": "client-secret",
            "name": "Example",
            "created_at": "2026-01-01T00:00:00.000+00:00",
            "updated_at": "2026-01-01T00:00:00.000+00:00"
        }))?;
        assert_eq!(
            secret_line(&auth_app, true).as_deref(),
            Some("client-secret")
        );
        assert!(secret_line(&auth_app, false)
            .is_some_and(|line| !line.contains("client-secret") && line.contains("app-id")));
        Ok(())
    }
}
