//! smbCloud Domains, as `/v1/registrar` returns it.

use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainResult {
    pub name: String,
    pub available: bool,
    #[serde(default)]
    pub premium: bool,
    pub reason: Option<String>,
    /// What the team pays for the first year.
    pub price_cents: Option<i64>,
    /// What each later year costs.
    pub renewal_price_cents: Option<i64>,
    pub currency: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainSearch {
    pub query: String,
    /// Whether this team may buy.
    pub registration_enabled: bool,
    pub results: Vec<DomainResult>,
}

/// A price held for a few minutes. Buying names the quote and its price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainQuote {
    pub id: String,
    pub name: String,
    pub years: i32,
    /// The shortest term the registry sells.
    pub min_years: i32,
    pub price_cents: i64,
    pub currency: String,
    pub quote_expires_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(u8)]
pub enum RegistrationState {
    Quoted = 0,
    Charging = 1,
    Charged = 2,
    Registering = 3,
    Active = 4,
    Failed = 5,
    Refunding = 6,
    Refunded = 7,
    Expired = 8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainRegistration {
    pub id: String,
    pub tenant_id: i64,
    pub project_id: Option<i64>,
    pub domain_id: Option<i64>,
    pub name: String,
    /// Which registrar holds the name.
    pub provider: i32,
    pub state: RegistrationState,
    pub years: i32,
    pub price_cents: i64,
    pub currency: String,
    pub auto_renew: bool,
    pub expires_at: Option<String>,
    pub created_at: Option<String>,
}

/// Who a team registers names under. Plain ASCII only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistrantContact {
    pub organization_name: Option<String>,
    pub first_name: String,
    pub last_name: String,
    pub address1: String,
    pub address2: Option<String>,
    pub city: String,
    pub state_province: String,
    pub postal_code: String,
    /// Two-letter country code.
    pub country: String,
    /// Like `+1.4155551234`.
    pub phone: String,
    pub email: String,
    /// Swedish organisation or personal number. Required in Sweden.
    pub registrant_number: Option<String>,
}

/// A domain a project has added, as the project's domains API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDomain {
    pub id: i64,
    pub name: String,
    /// Set once the team has proven it controls the name.
    pub verified_at: Option<String>,
    /// `managed` names are under a smbCloud zone and verify on their own.
    pub managed: bool,
    /// The record to publish to prove control, for names that are not managed.
    pub challenge: Option<serde_json::Value>,
}

impl ProjectDomain {
    pub fn is_verified(&self) -> bool {
        self.verified_at.is_some()
    }
}

/// A service that asks for a record to prove a domain is yours.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteVerificationProvider {
    pub key: String,
    pub label: String,
    pub hint: String,
}

/// One verification record in a domain's zone. `status` is `present` once the
/// domain's own nameservers answer with it, `propagating` before that.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteVerificationRecord {
    pub provider: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub value: String,
    pub status: String,
}

/// What `GET .../site_verifications` returns. `registered` is false for a name
/// that was not bought through smbCloud Domains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteVerifications {
    pub registered: bool,
    pub providers: Vec<SiteVerificationProvider>,
    pub records: Vec<SiteVerificationRecord>,
}

/// What `POST .../site_verifications` returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteVerificationAdded {
    pub status: String,
    pub record: SiteVerificationRecord,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_is_an_integer_on_the_wire() {
        let state: RegistrationState = serde_json::from_str("7").unwrap();
        assert_eq!(state, RegistrationState::Refunded);
        assert_eq!(
            serde_json::to_string(&RegistrationState::Active).unwrap(),
            "4"
        );
    }

    #[test]
    fn a_site_verification_record_reads_the_api_shape() {
        let body = r#"{"registered":true,"providers":[{"key":"google","label":"Google Search Console","hint":"h"}],
            "records":[{"provider":"google","type":"TXT","name":"example.com","value":"google-site-verification=abc","status":"present"}]}"#;
        let parsed: SiteVerifications = serde_json::from_str(body).unwrap();
        assert!(parsed.registered);
        assert_eq!(parsed.records[0].kind, "TXT");
        assert_eq!(parsed.records[0].status, "present");
    }
}
