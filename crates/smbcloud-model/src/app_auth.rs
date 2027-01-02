use crate::ar_date_format;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tsync::tsync;

#[derive(Serialize, Deserialize, Clone)]
pub struct AuthApp {
    pub id: String,
    /// Read from the API, never written back out: anything that serializes an
    /// Auth app (CLI, MCP, logs) must not carry the credential with it.
    #[serde(skip_serializing)]
    pub secret: Option<String>,
    pub name: String,
    // Serialized as a number by the API, like `Deployment`/`MailApp`. The
    // create/update payloads take it as a String because it comes from a CLI
    // arg — the two are intentionally different types.
    pub project_id: Option<i32>,
    pub support_email: Option<String>,
    /// Whether Sign in with Apple is enabled for this auth app.
    pub apple_oauth_enabled: Option<bool>,
    /// The Services ID used as the Apple OAuth client identifier.
    pub apple_oauth_client_id: Option<String>,
    /// Whether the required Apple OAuth credentials are configured.
    pub apple_oauth_configured: Option<bool>,
    /// Whether an Apple OAuth client secret has been stored.
    pub apple_oauth_secret_present: Option<bool>,
    /// Name shown on the hosted sign-in pages and auth emails. Unset means `name`.
    pub brand_display_name: Option<String>,
    /// Logo on the hosted sign-in pages and auth emails.
    pub brand_logo_url: Option<String>,
    /// Button and link colour there, as `#rgb` or `#rrggbb`.
    pub brand_accent_color: Option<String>,
    #[serde(with = "ar_date_format")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "ar_date_format")]
    pub updated_at: DateTime<Utc>,
}

// Written by hand to keep `secret` out of `{:?}`.
impl std::fmt::Debug for AuthApp {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthApp")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("project_id", &self.project_id)
            .finish_non_exhaustive()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AuthAppCreate {
    pub name: String,
    pub project_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub support_email: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct AuthAppUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub support_email: Option<String>,
}

impl AuthAppUpdate {
    pub fn is_empty(&self) -> bool {
        self.name.is_none() && self.support_email.is_none()
    }
}

/// A change to how the hosted sign-in pages look. `None` leaves a field as it
/// is; an empty string clears it, so the default applies again.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct BrandingUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_logo_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_accent_color: Option<String>,
}

impl BrandingUpdate {
    pub fn is_empty(&self) -> bool {
        self.brand_display_name.is_none()
            && self.brand_logo_url.is_none()
            && self.brand_accent_color.is_none()
    }

    /// The API's own rules, checked before sending.
    pub fn validate(&self) -> Result<(), &'static str> {
        if let Some(url) = self.brand_logo_url.as_deref() {
            let valid = url.is_empty()
                || url
                    .strip_prefix("https://")
                    .is_some_and(|rest| !rest.is_empty());
            if !valid {
                return Err("The logo URL has to start with https://.");
            }
        }
        if let Some(color) = self.brand_accent_color.as_deref() {
            let valid = color.is_empty()
                || color.strip_prefix('#').is_some_and(|hex| {
                    matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit())
                });
            if !valid {
                return Err("The accent colour has to be #rgb or #rrggbb.");
            }
        }
        Ok(())
    }
}

/// Where an Auth app's sending domain stands: the domain of its support email.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SendingDomainStatus {
    pub domain: String,
    /// The mail provider has seen the DNS records.
    pub ses_verified: bool,
    /// The records below have been asked for.
    pub identity_requested: bool,
    /// The Auth app may send from this domain.
    pub domain_allowed: bool,
    #[serde(default)]
    pub dns_records: Vec<SendingDnsRecord>,
}

/// One DNS record the sending domain has to publish.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SendingDnsRecord {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub value: String,
}

/// A public OAuth client registered against an AuthApp for the hosted
/// Authorization Code + PKCE flow.
///
/// These are public clients: no client secret is issued, so security rests on
/// PKCE plus the `redirect_uris` allowlist. `redirect_uris` is a newline-
/// separated list. `client_id` is the public identifier (prefixed `auc_`) sent
/// in the `/authorize` request.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct AuthAppClient {
    pub id: i64,
    pub client_id: String,
    pub name: String,
    pub redirect_uris: String,
    pub confidential: bool,
    pub auth_app_id: String,
    /// This client's own branding. A set field replaces the Auth app's.
    #[serde(default)]
    pub brand_display_name: Option<String>,
    #[serde(default)]
    pub brand_logo_url: Option<String>,
    #[serde(default)]
    pub brand_accent_color: Option<String>,
    #[serde(with = "ar_date_format")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "ar_date_format")]
    pub updated_at: DateTime<Utc>,
}

/// Request body for registering a new public OAuth client on an AuthApp.
/// `redirect_uris` is a newline-separated allowlist; each entry must be https,
/// a loopback http URL, or a custom scheme (native apps).
#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct AuthAppClientCreate {
    pub name: String,
    pub redirect_uris: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn auth_app_apple_settings_are_optional_and_typed() -> Result<(), serde_json::Error> {
        let mut payload = json!({
            "id": "app-id",
            "name": "Example",
            "created_at": "2026-09-30T08:00:00.000+00:00",
            "updated_at": "2026-09-30T08:00:00.000+00:00"
        });
        let legacy: AuthApp = serde_json::from_value(payload.clone())?;
        assert_eq!(legacy.apple_oauth_enabled, None);
        assert_eq!(legacy.apple_oauth_client_id, None);
        assert_eq!(legacy.apple_oauth_configured, None);
        assert_eq!(legacy.apple_oauth_secret_present, None);

        payload["apple_oauth_enabled"] = json!(true);
        payload["apple_oauth_client_id"] = json!("com.example.web");
        payload["apple_oauth_configured"] = json!(true);
        payload["apple_oauth_secret_present"] = json!(true);
        let configured: AuthApp = serde_json::from_value(payload)?;
        assert_eq!(configured.apple_oauth_enabled, Some(true));
        assert_eq!(
            configured.apple_oauth_client_id.as_deref(),
            Some("com.example.web")
        );
        assert_eq!(configured.apple_oauth_configured, Some(true));
        assert_eq!(configured.apple_oauth_secret_present, Some(true));

        let serialized = serde_json::to_value(&configured)?;
        assert_eq!(serialized["apple_oauth_enabled"], json!(true));
        assert_eq!(
            serialized["apple_oauth_client_id"],
            json!("com.example.web")
        );
        assert_eq!(serialized["apple_oauth_configured"], json!(true));
        assert_eq!(serialized["apple_oauth_secret_present"], json!(true));
        Ok(())
    }

    #[test]
    fn auth_app_secret_is_read_but_never_written_out() -> Result<(), serde_json::Error> {
        let auth_app: AuthApp = serde_json::from_value(json!({
            "id": "app-id",
            "secret": "client-secret",
            "name": "Example",
            "created_at": "2026-09-30T08:00:00.000+00:00",
            "updated_at": "2026-09-30T08:00:00.000+00:00"
        }))?;
        assert_eq!(auth_app.secret.as_deref(), Some("client-secret"));
        assert!(!serde_json::to_string(&auth_app)?.contains("client-secret"));
        assert!(!format!("{auth_app:?}").contains("client-secret"));
        Ok(())
    }

    #[test]
    fn branding_update_sends_only_what_changes() -> Result<(), serde_json::Error> {
        let update = BrandingUpdate {
            brand_accent_color: Some("#2a2".to_owned()),
            brand_logo_url: Some(String::new()),
            ..Default::default()
        };
        assert_eq!(update.validate(), Ok(()));
        assert_eq!(
            serde_json::to_value(update)?,
            json!({ "brand_accent_color": "#2a2", "brand_logo_url": "" })
        );
        Ok(())
    }

    #[test]
    fn branding_update_refuses_what_the_api_would() {
        for color in ["2a2a2a", "#12", "#gggggg", "red"] {
            let update = BrandingUpdate {
                brand_accent_color: Some(color.to_owned()),
                ..Default::default()
            };
            assert!(update.validate().is_err(), "{color}");
        }
        for url in ["http://example.com/logo.png", "https://", "logo.png"] {
            let update = BrandingUpdate {
                brand_logo_url: Some(url.to_owned()),
                ..Default::default()
            };
            assert!(update.validate().is_err(), "{url}");
        }
    }

    #[test]
    fn auth_app_client_reads_its_branding_overrides() -> Result<(), serde_json::Error> {
        let client: AuthAppClient = serde_json::from_value(json!({
            "id": 1,
            "client_id": "auc_example",
            "name": "Example app",
            "redirect_uris": "com.example.app://auth/callback",
            "confidential": false,
            "auth_app_id": "app-id",
            "brand_display_name": "Example",
            "brand_logo_url": null,
            "created_at": "2026-09-30T08:00:00.000+00:00",
            "updated_at": "2026-09-30T08:00:00.000+00:00"
        }))?;
        assert_eq!(client.brand_display_name.as_deref(), Some("Example"));
        assert_eq!(client.brand_logo_url, None);
        assert_eq!(client.brand_accent_color, None);
        Ok(())
    }

    #[test]
    fn test_auth_app_create() {
        let auth_app_create = AuthAppCreate {
            name: "test".to_owned(),
            project_id: "1".to_owned(),
            support_email: None,
        };
        let json = json!({
            "name": "test",
            "project_id": "1",
        });
        assert_eq!(serde_json::to_value(auth_app_create).unwrap(), json);
    }
}
