use console::style;
use smbcloud_email_sdk::EmailMessage;
use smbcloud_model::mail::{
    MailApp, MailInbox, MailInboxSendReceipt, MailMessage, MailStatus, MailTestEmailDelivery,
};
use std::collections::HashMap;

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

fn print_string_map(title: &str, values: &HashMap<String, String>) {
    if values.is_empty() {
        return;
    }

    print_heading(title);
    let mut pairs: Vec<_> = values.iter().collect();
    pairs.sort_by(|left, right| left.0.cmp(right.0));

    for (key, value) in pairs {
        print_field(key, value);
    }
}

pub(crate) fn print_mail_apps(mail_apps: &[MailApp]) {
    print_heading("Mail apps");

    if mail_apps.is_empty() {
        println!("No mail apps found.");
        return;
    }

    for mail_app in mail_apps {
        println!(
            "{} {} ({}) [{}] project={} inboxes={}",
            mail_app.id,
            style(&mail_app.name).bold(),
            mail_app.domain,
            mail_app.status,
            mail_app.project_id,
            mail_app.inboxes.len()
        );
    }
}

pub(crate) fn print_mail_app_detail(mail_app: &MailApp) {
    print_heading("Mail app");
    print_field("ID", &mail_app.id);
    print_field("Name", &mail_app.name);
    print_field("Domain", &mail_app.domain);
    print_field("Status", mail_app.status.to_string());
    print_field("AWS region", &mail_app.aws_region);
    print_field("Project ID", mail_app.project_id.to_string());
    print_field("Tenant ID", mail_app.tenant_id.to_string());
    print_optional_field("Billing", mail_app.billing_status.as_deref());
    if mail_app.billing_active == Some(false) {
        println!("Choose a Mail plan in the web console before setting up this app.");
    } else {
        print_field("SES inbound MX", &mail_app.ses_inbound_mx_value);
        print_field("Inbound bucket", &mail_app.inbound_bucket_name);
        print_field("Inbound prefix", &mail_app.inbound_email_key_prefix);
    }
    print_field("Created at", mail_app.created_at.to_rfc3339());
    print_field("Updated at", mail_app.updated_at.to_rfc3339());
    if mail_app.billing_active != Some(false) {
        print_string_map("Lambda config", &mail_app.lambda_config);
    }

    print_heading("Inboxes");
    if mail_app.inboxes.is_empty() {
        println!("No inboxes configured.");
        return;
    }

    for inbox in &mail_app.inboxes {
        println!(
            "{} {} -> {} [{}]",
            inbox.id,
            style(&inbox.full_address).bold(),
            inbox.forward_to_email,
            inbox.status
        );
    }
}

pub(crate) fn print_mail_inbox_detail(mail_inbox: &MailInbox) {
    print_heading("Mail inbox");
    print_field("ID", &mail_inbox.id);
    print_field("Mail app ID", &mail_inbox.mail_app_id);
    print_field("Project ID", mail_inbox.project_id.to_string());
    print_field("Tenant ID", mail_inbox.tenant_id.to_string());
    print_field("Local part", &mail_inbox.local_part);
    print_field("Inbox email", &mail_inbox.inbox_email);
    print_field("Forward target", &mail_inbox.forward_to_email);
    print_field("Sender email", &mail_inbox.sender_email);
    print_field("Status", mail_inbox.status.to_string());
    print_field("Email key prefix", &mail_inbox.email_key_prefix);
    print_field("Created at", mail_inbox.created_at.to_rfc3339());
    print_field("Updated at", mail_inbox.updated_at.to_rfc3339());
    print_optional_field(
        "Last test email sent at",
        mail_inbox
            .last_test_email_sent_at
            .as_ref()
            .map(|value| value.to_rfc3339())
            .as_deref(),
    );
    print_string_map("Lambda config", &mail_inbox.lambda_config);
}

/// What still has to happen before a new inbox can be used. Creating one does
/// not say that it is inactive, or that a password link was emailed.
pub(crate) fn mail_inbox_next_steps(mail_inbox: &MailInbox) -> Vec<String> {
    let address = &mail_inbox.full_address;
    let mut steps = Vec::new();
    match &mail_inbox.account {
        Some(account) if account.password_link_pending => steps.push(format!(
            "{address} has no password yet. The link to set one is emailed to whoever added \
             the mailbox, not to {address}. It works for 6 hours, so check spam if you do not \
             see it."
        )),
        Some(account) if account.exists => steps.push(format!(
            "{address} already has a smbCloud MailX account and signs in with its current password."
        )),
        _ => {}
    }
    let url = format!(
        "https://console.smbcloud.xyz/projects/{}/mail/{}/inboxes/{}",
        mail_inbox.project_id, mail_inbox.mail_app_id, mail_inbox.id
    );
    steps.push(if mail_inbox.status == MailStatus::PendingDns {
        format!("The inbox is not active yet. Activate it in the console: {url}")
    } else {
        format!("Manage the inbox in the console: {url}")
    });
    steps
}

pub(crate) fn print_next_steps(steps: &[String]) {
    print_heading("Next");
    for step in steps {
        println!("{step}");
    }
}

pub(crate) fn print_mail_test_delivery(delivery: &MailTestEmailDelivery) {
    print_heading("Mail test delivery");
    print_field("Message ID", &delivery.message_id);
    print_field("Recipient", &delivery.recipient_email);
    print_field("Delivery method", &delivery.delivery_method);
    print_field("Sent at", &delivery.sent_at);
}

pub(crate) fn print_sent_email(message: &EmailMessage) {
    print_heading("Sent email");
    print_field("Message ID", &message.id);
    print_field("Status", format!("{:?}", message.status));
    print_field("From", &message.from_email);
    print_field("To", message.to_emails.join(", "));
    print_optional_field("Subject", message.subject.as_deref());
    print_optional_field("Sent at", message.sent_at.as_deref());
    print_optional_field("Idempotency key", message.idempotency_key.as_deref());
}

pub(crate) fn print_inbox_receipt(receipt: &MailInboxSendReceipt) {
    print_heading("Sent email");
    print_field("Message ID", &receipt.message_id);
    print_field("To", receipt.to_emails.join(", "));
    print_field("Sent at", &receipt.sent_at);
}

pub(crate) fn print_mail_messages(messages: &[MailMessage]) {
    print_heading("Mail messages");

    if messages.is_empty() {
        println!("No mail messages found.");
        return;
    }

    for message in messages {
        println!(
            "{} {} from {} [{}]",
            message.id,
            message
                .subject
                .clone()
                .unwrap_or_else(|| "(no subject)".to_string()),
            message.from_email,
            message.status
        );
        if let Some(text_preview) = &message.text_preview {
            println!("  {}", text_preview);
        }
    }
}

pub(crate) fn print_mail_message_detail(message: &MailMessage) {
    print_heading("Mail message");
    print_field("ID", &message.id);
    print_field("Inbox ID", &message.mail_inbox_id);
    print_field("Status", message.status.to_string());
    print_field("Provider message ID", &message.provider_message_id);
    print_field("Original recipient", &message.original_recipient_email);
    print_field("From email", &message.from_email);
    print_optional_field("From name", message.from_name.as_deref());
    print_optional_field("Subject", message.subject.as_deref());
    print_optional_field("Text preview", message.text_preview.as_deref());
    print_optional_field("Forward error", message.forward_error.as_deref());
    print_field("Received at", message.received_at.to_rfc3339());
    print_optional_field(
        "Forwarded at",
        message
            .forwarded_at
            .as_ref()
            .map(|value| value.to_rfc3339())
            .as_deref(),
    );
    print_optional_field(
        "Size bytes",
        message.size_bytes.map(|value| value.to_string()).as_deref(),
    );
    if !message.to_emails.is_empty() {
        print_field("To", message.to_emails.join(", "));
    }
    if !message.cc_emails.is_empty() {
        print_field("CC", message.cc_emails.join(", "));
    }
    if !message.forward_recipients.is_empty() {
        print_field("Forward recipients", message.forward_recipients.join(", "));
    }
    print_optional_field("S3 bucket", message.s3_bucket.as_deref());
    print_optional_field("S3 key", message.s3_key.as_deref());
    print_optional_field("Text body", message.text_body.as_deref());
    print_optional_field("HTML body", message.html_body.as_deref());
    print_string_map("Headers", &message.headers_json);
}

#[cfg(test)]
mod tests {
    use super::*;
    use smbcloud_model::mail::MailInboxAccount;

    fn inbox(status: MailStatus, account: Option<MailInboxAccount>) -> MailInbox {
        MailInbox {
            id: "inbox".into(),
            local_part: "hello".into(),
            full_address: "hello@example.com".into(),
            inbox_email: "hello@example.com".into(),
            sender_email: "hello@example.com".into(),
            forward_to_email: String::new(),
            mail_app_id: "app".into(),
            project_id: 1,
            tenant_id: 1,
            last_test_email_sent_at: None,
            created_at: Default::default(),
            updated_at: Default::default(),
            status,
            email_key_prefix: String::new(),
            lambda_config: HashMap::new(),
            account,
        }
    }

    fn account(password_link_pending: bool) -> Option<MailInboxAccount> {
        Some(MailInboxAccount {
            exists: true,
            linked: true,
            password_link_pending,
            recovery_email_verified: false,
            recovery_email: None,
        })
    }

    #[test]
    fn a_new_inbox_says_how_to_get_a_password_and_activate_it() {
        let steps = mail_inbox_next_steps(&inbox(MailStatus::PendingDns, account(true)));

        assert!(steps[0].contains("emailed to whoever added the mailbox"));
        assert!(steps[1].contains("Activate it"));
        assert!(steps[1].ends_with("/projects/1/mail/app/inboxes/inbox"));
    }

    #[test]
    fn an_existing_account_is_not_told_about_a_link() {
        let steps = mail_inbox_next_steps(&inbox(MailStatus::Active, account(false)));

        assert!(steps[0].contains("current password"));
        assert!(steps[1].starts_with("Manage the inbox"));
    }

    #[test]
    fn an_answer_without_the_account_still_says_to_activate() {
        let steps = mail_inbox_next_steps(&inbox(MailStatus::PendingDns, None));

        assert_eq!(steps.len(), 1);
    }
}
