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

/// The zone holding a domain's records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsZone {
    pub name: String,
    #[serde(default)]
    pub nameservers: Vec<String>,
}

/// A record's value, apart from its type and name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsRecordValue {
    pub content: String,
    pub priority: Option<u16>,
    /// Seconds, or 1 for the provider's automatic TTL.
    pub ttl: Option<u32>,
    /// Whether traffic goes through the DNS host's proxy.
    pub proxied: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsRecord {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    #[serde(flatten)]
    pub value: DnsRecordValue,
}

/// `GET .../dns_records`. `provider` is `smbcloud` for a name bought through
/// smbCloud Domains, else the DNS host smbCloud is connected to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsRecordList {
    pub provider: String,
    pub zone: DnsZone,
    pub records: Vec<DnsRecord>,
}

/// One record of a set: what it is now and what it becomes. `action` is
/// `create`, `update` or `unchanged`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsRecordChange {
    pub action: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub before: Option<DnsRecordValue>,
    pub after: DnsRecordValue,
}

/// `PUT .../dns_records`. Nothing is ever deleted by a set. `changes` and
/// `warnings` are empty for a bought name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsRecordResult {
    pub provider: String,
    pub zone: DnsZone,
    pub records: Vec<DnsRecord>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub created: u32,
    #[serde(default)]
    pub updated: u32,
    #[serde(default)]
    pub unchanged: u32,
    #[serde(default)]
    pub changes: Vec<DnsRecordChange>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// `SavedDnsLogin::provider` for a Namecheap login.
pub const NAMECHEAP_PROVIDER: i32 = 0;
/// `SavedDnsLogin::provider` for a GoDaddy login.
pub const GODADDY_PROVIDER: i32 = 1;

/// A saved login at a DNS host. The key is only ever returned masked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedDnsLogin {
    /// 0 is Namecheap, 1 is GoDaddy.
    pub provider: i32,
    pub api_user: String,
    pub masked_key: String,
}

/// `GET /v1/tenants/:id/dns_credentials`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsLoginList {
    #[serde(default)]
    pub credentials: Vec<SavedDnsLogin>,
    /// The address to whitelist in the Namecheap API settings.
    pub namecheap_client_ip: Option<String>,
}

/// A team's saved Namecheap login, as `status` reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamecheapConnectionState {
    pub connection: Option<SavedDnsLogin>,
    pub client_ip: Option<String>,
}

impl From<DnsLoginList> for NamecheapConnectionState {
    fn from(list: DnsLoginList) -> Self {
        Self {
            connection: list
                .credentials
                .into_iter()
                .find(|login| login.provider == NAMECHEAP_PROVIDER),
            client_ip: list.namecheap_client_ip,
        }
    }
}

/// A team's saved GoDaddy login, as `status` reports it. `api_user` holds the
/// GoDaddy API key, which GoDaddy treats as an identifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GodaddyConnectionState {
    pub connection: Option<SavedDnsLogin>,
}

impl From<DnsLoginList> for GodaddyConnectionState {
    fn from(list: DnsLoginList) -> Self {
        Self {
            connection: list
                .credentials
                .into_iter()
                .find(|login| login.provider == GODADDY_PROVIDER),
        }
    }
}

/// A team's saved Cloudflare sign-in. Tokens are never returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudflareConnection {
    #[serde(default)]
    pub accounts: Vec<CloudflareAccount>,
    #[serde(default)]
    pub scopes: Vec<String>,
    /// Cloudflare no longer accepts the sign-in.
    pub broken: bool,
    pub connected_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudflareAccount {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudflareConnectionState {
    /// Whether teams can connect Cloudflare right now.
    pub available: bool,
    pub connection: Option<CloudflareConnection>,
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
    fn dns_answers_read_both_providers() {
        let bought = r#"{"provider":"smbcloud","zone":{"id":"z","name":"example.com","nameservers":["a.example.net"]},
            "records":[{"id":"r","type":"MX","name":"example.com","content":"mail.example.net","ttl":1,"priority":10}],
            "created":0,"updated":1,"unchanged":0,"dry_run":false}"#;
        let result: DnsRecordResult = serde_json::from_str(bought).unwrap();
        assert_eq!(result.records[0].value.priority, Some(10));
        assert!(result.changes.is_empty());

        let connected = r#"{"provider":"cloudflare","zone":{"name":"example.com","nameservers":[]},
            "dry_run":true,"created":1,"updated":0,"unchanged":0,"deleted":0,"warnings":[],"records":[],
            "changes":[{"action":"create","type":"A","name":"example.com","before":null,
            "after":{"content":"192.0.2.1","ttl":1,"proxied":false}}]}"#;
        let result: DnsRecordResult = serde_json::from_str(connected).unwrap();
        assert_eq!(result.changes[0].after.proxied, Some(false));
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
