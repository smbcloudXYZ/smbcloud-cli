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

/// A Mail app as `GET /v1/mailx/mail_apps` lists it, cut down to what
/// sending needs: the inboxes this login may send from.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailxApp {
    #[serde(default)]
    pub inboxes: Vec<MailxInbox>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailxInbox {
    pub id: String,
    pub mail_app_id: String,
    pub sender_email: String,
}

/// A plain-text message sent from an inbox. `to_email` is comma-separated.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailInboxMessage {
    pub to_email: String,
    pub subject: Option<String>,
    pub body_text: String,
}

/// What the API answers once an inbox message has been handed over.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailInboxSendReceipt {
    pub message_id: String,
    pub to_emails: Vec<String>,
    pub sent_at: String,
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
    /// Printed, with the postal address, at the foot of marketing broadcasts.
    #[serde(default)]
    pub sender_legal_name: Option<String>,
    #[serde(default)]
    pub sender_postal_address: Option<String>,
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
    /// Sent when one inbox is returned, not in the list inside a Mail app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<MailInboxAccount>,
}

/// The MailX account behind a mailbox address.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
pub struct MailInboxAccount {
    pub exists: bool,
    pub linked: bool,
    pub password_link_pending: bool,
    #[serde(default)]
    pub recovery_email_verified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_email: Option<String>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender_legal_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender_postal_address: Option<String>,
}

impl MailAppUpdate {
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.domain.is_none()
            && self.aws_region.is_none()
            && self.sender_legal_name.is_none()
            && self.sender_postal_address.is_none()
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

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailAudience {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub contacts_count: u64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, Debug, Clone)]
pub struct MailAudienceCreate {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Whether a contact agreed to marketing mail. `Unknown` is not a yes.
#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum MailConsentStatus {
    #[default]
    Unknown = 0,
    Granted = 1,
    Withdrawn = 2,
}

impl Display for MailConsentStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MailConsentStatus::Unknown => write!(f, "unknown"),
            MailConsentStatus::Granted => write!(f, "granted"),
            MailConsentStatus::Withdrawn => write!(f, "withdrawn"),
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailContact {
    pub id: String,
    pub email: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub unsubscribed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub consent_status: MailConsentStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, Debug, Clone)]
pub struct MailContactCreate {
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
}

/// One address per line, `email,first_name,last_name`. The consent fields go
/// together: where and when these people said yes to marketing mail.
#[derive(Serialize, Debug, Clone)]
pub struct MailContactImport {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consent_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consented_at: Option<String>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailContactImportResult {
    pub created: u64,
    pub skipped: u64,
    pub invalid: u64,
}

#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum MailBroadcastStatus {
    #[default]
    Draft = 0,
    Scheduled = 1,
    Queued = 2,
    Sending = 3,
    Sent = 4,
    Canceled = 5,
    Failed = 6,
}

impl Display for MailBroadcastStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            MailBroadcastStatus::Draft => "draft",
            MailBroadcastStatus::Scheduled => "scheduled",
            MailBroadcastStatus::Queued => "queued",
            MailBroadcastStatus::Sending => "sending",
            MailBroadcastStatus::Sent => "sent",
            MailBroadcastStatus::Canceled => "canceled",
            MailBroadcastStatus::Failed => "failed",
        };
        write!(f, "{name}")
    }
}

/// Marketing goes only to contacts who agreed. A service notice is about the
/// person's own account and needs a written reason.
#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum MailBroadcastPurpose {
    #[default]
    Marketing = 0,
    Service = 1,
}

impl Display for MailBroadcastPurpose {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MailBroadcastPurpose::Marketing => write!(f, "marketing"),
            MailBroadcastPurpose::Service => write!(f, "service"),
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailBroadcast {
    pub id: String,
    #[serde(default)]
    pub purpose: MailBroadcastPurpose,
    pub status: MailBroadcastStatus,
    pub from_email: String,
    pub from_name: Option<String>,
    pub service_reason: Option<String>,
    pub subject: String,
    pub body_html: Option<String>,
    pub body_text: Option<String>,
    pub mail_audience_id: Option<String>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub sent_at: Option<DateTime<Utc>>,
    pub recipients_count: u64,
    pub failed_count: u64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Fields of a draft. On update, only what is set changes.
#[derive(Serialize, Debug, Clone, Default)]
pub struct MailBroadcastInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mail_audience_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purpose: Option<MailBroadcastPurpose>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_html: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_text: Option<String>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailBroadcastSkipped {
    pub no_consent: u64,
    pub unsubscribed: u64,
    pub suppressed: u64,
}

/// Who would get a broadcast if it were sent now.
#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailBroadcastAudienceSummary {
    pub recipients: u64,
    pub skipped: MailBroadcastSkipped,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailBroadcastPreview {
    pub from: String,
    pub subject: String,
    pub html: Option<String>,
    pub text: Option<String>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailBroadcastTestReceipt {
    pub sent_to: String,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailBroadcastMetrics {
    pub recipients: u64,
    pub sent: u64,
    pub skipped: u64,
    pub failed: u64,
    pub pending: u64,
    pub delivered: u64,
    pub bounced: u64,
    pub complained: u64,
}

#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum MailSequenceStatus {
    #[default]
    Active = 0,
    Paused = 1,
}

impl Display for MailSequenceStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MailSequenceStatus::Active => write!(f, "active"),
            MailSequenceStatus::Paused => write!(f, "paused"),
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailSequenceStep {
    pub delay_minutes: u32,
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_html: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_text: Option<String>,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub struct MailSequence {
    pub id: String,
    pub name: String,
    pub status: MailSequenceStatus,
    pub from_email: String,
    pub from_name: Option<String>,
    pub service_reason: String,
    pub steps: Vec<MailSequenceStep>,
}

/// Also the shape of `smb mail sequence new --file`, so an unknown key is an
/// error rather than a setting silently dropped.
#[derive(Deserialize, Serialize, Debug, Clone, Default)]
#[serde(deny_unknown_fields)]
pub struct MailSequenceInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<MailSequenceStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_reason: Option<String>,
    /// Replaces every step when given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<MailSequenceStep>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broadcast_reads_the_integer_enums_the_api_sends() {
        let broadcast: MailBroadcast = serde_json::from_value(serde_json::json!({
            "id": "5f0c2a9e-3a53-4f3b-9d5e-1f2b6c7d8e90",
            "purpose": 1,
            "status": 2,
            "from_email": "news@example.com",
            "from_name": null,
            "service_reason": "Policy change",
            "subject": "Hello",
            "body_html": "<p>Hi</p>",
            "body_text": null,
            "mail_audience_id": null,
            "scheduled_at": null,
            "sent_at": null,
            "recipients_count": 0,
            "failed_count": 0,
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z"
        }))
        .expect("broadcast");

        assert_eq!(broadcast.purpose, MailBroadcastPurpose::Service);
        assert_eq!(broadcast.status, MailBroadcastStatus::Queued);
    }

    #[test]
    fn sequence_file_refuses_an_unknown_key() {
        let parsed = serde_json::from_value::<MailSequenceInput>(
            serde_json::json!({ "name": "confirm", "delay": 5 }),
        );

        assert!(parsed.is_err());
    }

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
    fn mail_inbox_reads_its_account_and_tolerates_its_absence() {
        let mut payload = serde_json::json!({
            "id": "5f0c2a9e-3a53-4f3b-9d5e-1f2b6c7d8e90",
            "local_part": "hello",
            "full_address": "hello@example.com",
            "inbox_email": "hello@example.com",
            "sender_email": "hello@example.com",
            "forward_to_email": "",
            "mail_app_id": "app",
            "project_id": 1,
            "tenant_id": 1,
            "last_test_email_sent_at": null,
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
            "status": 0,
            "email_key_prefix": "v1/inbound"
        });

        let listed: MailInbox = serde_json::from_value(payload.clone()).unwrap();
        assert_eq!(listed.account, None);

        payload["account"] = serde_json::json!({
            "exists": true,
            "linked": true,
            "password_link_pending": true,
            "recovery_email_verified": false,
            "recovery_email": null
        });

        let created: MailInbox = serde_json::from_value(payload).unwrap();
        assert!(created
            .account
            .is_some_and(|account| account.password_link_pending));
    }
}
