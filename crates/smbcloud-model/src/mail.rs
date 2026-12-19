use {
    chrono::{DateTime, Utc},
    serde::{Deserialize, Serialize},
    serde_repr::{Deserialize_repr, Serialize_repr},
    std::{collections::HashMap, fmt::Display},
};

#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum MailStatus {
    #[default]
    PendingDns = 0,
    Active = 1,
    Suspended = 2,
}

impl Display for MailStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MailStatus::PendingDns => write!(f, "pending_dns"),
            MailStatus::Active => write!(f, "active"),
            MailStatus::Suspended => write!(f, "suspended"),
        }
    }
}

#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum MailMessageStatus {
    #[default]
    Received = 0,
    Forwarded = 1,
    ForwardFailed = 2,
}

impl Display for MailMessageStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MailMessageStatus::Received => write!(f, "received"),
            MailMessageStatus::Forwarded => write!(f, "forwarded"),
            MailMessageStatus::ForwardFailed => write!(f, "forward_failed"),
        }
    }
}

/// One DNS record a Mail app's domain needs, with the result of the last check.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailDnsRecord {
    pub key: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// Relative to the Mail domain, `@` for the domain itself. `None` while the
    /// value has not been issued yet.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub fqdn: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub note: Option<String>,
    /// `present`, `propagating`, `missing`, `wrong` or `unknown`. `None` on the
    /// plain list, before a check has run.
    #[serde(default)]
    pub status: Option<String>,
    /// What is at the name now, when it is not the expected value.
    #[serde(default)]
    pub existing: Vec<String>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailDnsSkipped {
    pub key: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub fqdn: Option<String>,
    pub reason: String,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailDnsPublished {
    pub key: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub fqdn: Option<String>,
}

/// The DNS records of a Mail app and, for a check or a publish, how each stands.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailDns {
    pub domain: String,
    #[serde(default)]
    pub registrar: Option<String>,
    #[serde(default)]
    pub can_publish: bool,
    #[serde(default)]
    pub publish_blocked_reason: Option<String>,
    pub records: Vec<MailDnsRecord>,
    /// Only in the answer to a publish.
    #[serde(default)]
    pub published: Vec<MailDnsPublished>,
    #[serde(default)]
    pub skipped: Vec<MailDnsSkipped>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailApp {
    // UUIDs, not sequence numbers. The API moved mail_apps, mail_inboxes and
    // mail_messages onto UUID primary keys; leaving these as i32 made every
    // `smb mail *` command and every mail MCP tool fail to deserialize with
    // "invalid type: string ..., expected i32". tenant_id and project_id are
    // still integers.
    pub id: String,
    pub name: String,
    pub domain: String,
    pub aws_region: String,
    pub project_id: i32,
    pub tenant_id: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub status: MailStatus,
    // `None` from an API that does not report billing. For an unpaid app the
    // API sends the setup values below as empty rather than omitting them.
    #[serde(default)]
    pub billing_active: Option<bool>,
    #[serde(default)]
    pub billing_status: Option<String>,
    pub ses_inbound_mx_value: String,
    pub inbound_bucket_name: String,
    pub inbound_email_key_prefix: String,
    #[serde(default)]
    pub lambda_config: HashMap<String, String>,
    #[serde(default)]
    pub inboxes: Vec<MailInbox>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailInbox {
    pub id: String,
    pub local_part: String,
    pub full_address: String,
    pub inbox_email: String,
    pub sender_email: String,
    pub forward_to_email: String,
    pub mail_app_id: String,
    pub project_id: i32,
    pub tenant_id: i32,
    pub last_test_email_sent_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub status: MailStatus,
    pub email_key_prefix: String,
    #[serde(default)]
    pub lambda_config: HashMap<String, String>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailMessage {
    pub id: String,
    pub mail_inbox_id: String,
    pub provider_message_id: String,
    pub original_recipient_email: String,
    pub from_email: String,
    pub from_name: Option<String>,
    pub subject: Option<String>,
    pub text_preview: Option<String>,
    pub size_bytes: Option<i64>,
    pub forwarded_at: Option<DateTime<Utc>>,
    pub forward_error: Option<String>,
    pub received_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub status: MailMessageStatus,
    pub text_body: Option<String>,
    pub html_body: Option<String>,
    #[serde(default)]
    pub to_emails: Vec<String>,
    #[serde(default)]
    pub cc_emails: Vec<String>,
    #[serde(default)]
    pub forward_recipients: Vec<String>,
    #[serde(default)]
    pub headers_json: HashMap<String, String>,
    pub s3_bucket: Option<String>,
    pub s3_key: Option<String>,
}

#[derive(Serialize, Debug, Clone)]
pub struct MailAppCreate {
    pub name: String,
    pub project_id: String,
    pub domain: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aws_region: Option<String>,
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct MailAppUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aws_region: Option<String>,
}

impl MailAppUpdate {
    pub fn is_empty(&self) -> bool {
        self.name.is_none() && self.domain.is_none() && self.aws_region.is_none()
    }
}

#[derive(Serialize, Debug, Clone)]
pub struct MailInboxCreate {
    pub local_part: String,
    pub forward_to_email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender_email: Option<String>,
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct MailInboxUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_part: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forward_to_email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender_email: Option<String>,
}

impl MailInboxUpdate {
    pub fn is_empty(&self) -> bool {
        self.local_part.is_none() && self.forward_to_email.is_none() && self.sender_email.is_none()
    }
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct MailTestEmailRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipient_email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailTestEmailDelivery {
    pub message_id: String,
    pub recipient_email: String,
    pub delivery_method: String,
    pub sent_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_app_reads_billing_state_and_tolerates_its_absence() {
        let mut payload = serde_json::json!({
            "id": "5f0c2a9e-3a53-4f3b-9d5e-1f2b6c7d8e90",
            "name": "Example Mail",
            "domain": "example.com",
            "aws_region": "eu-north-1",
            "project_id": 1,
            "tenant_id": 1,
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
            "status": 0,
            "ses_inbound_mx_value": "",
            "inbound_bucket_name": "",
            "inbound_email_key_prefix": "v1/inbound",
            "lambda_config": {},
            "inboxes": []
        });

        let without: MailApp = serde_json::from_value(payload.clone()).unwrap();
        assert_eq!(without.billing_active, None);
        assert_eq!(without.billing_status, None);

        payload["billing_active"] = serde_json::json!(false);
        payload["billing_status"] = serde_json::json!("inactive");

        let unpaid: MailApp = serde_json::from_value(payload).unwrap();
        assert_eq!(unpaid.billing_active, Some(false));
        assert_eq!(unpaid.billing_status.as_deref(), Some("inactive"));
    }

    #[test]
    fn mail_dns_reads_a_check_and_tolerates_missing_fields() {
        let payload = serde_json::json!({
            "domain": "example.com",
            "registrar": null,
            "can_publish": false,
            "publish_blocked_reason": "Add the records by hand.",
            "records": [
                {"key": "mx", "type": "MX", "name": "@", "fqdn": "example.com",
                 "value": "10 inbound-smtp.eu-north-1.amazonaws.com", "required": true,
                 "note": null, "status": "wrong", "existing": ["10 mx1.example.net"]},
                {"key": "ses_txt", "type": "TXT", "name": "_amazonses", "fqdn": null,
                 "value": null, "required": true, "status": null, "existing": []}
            ]
        });

        let dns: MailDns = serde_json::from_value(payload).unwrap();

        assert_eq!(dns.records[0].status.as_deref(), Some("wrong"));
        assert_eq!(dns.records[0].existing, vec!["10 mx1.example.net"]);
        assert!(dns.records[1].value.is_none());
        assert!(dns.published.is_empty());
    }
}
