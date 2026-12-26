//! Shared plumbing for outbound email.
//!
//! There are two routes. With a Mail app API key (`smb_mail_…`), from
//! `--api-key` or `SMB_MAIL_API_KEY`, a message goes through the send API,
//! which is scoped to that app's verified domain and takes every field.
//! Without one, the `smb login` session sends plain text from an inbox the
//! user can send from, as the MailX app does.
//!
//! Both `smb mail send` and the `mail_send` MCP tool come through [`send_mail`]
//! so the choice, the validation and the error wording stay in one place.

use {
    crate::client,
    anyhow::{anyhow, Result},
    serde::Serialize,
    smbcloud_email_sdk::{EmailClient, EmailCredentials, EmailMessage, Environment, SendEmail},
    smbcloud_mail::mailx::{get_mailx_apps, send_inbox_message},
    smbcloud_model::mail::{MailInboxMessage, MailInboxSendReceipt, MailxApp, MailxInbox},
};

/// Environment variable holding the Mail app API key.
pub const API_KEY_ENV: &str = "SMB_MAIL_API_KEY";

/// One outbound message, in the shape both front-ends collect it.
#[derive(Debug, Default)]
pub struct OutboundEmail {
    pub from: String,
    pub to: Vec<String>,
    pub subject: Option<String>,
    pub html: Option<String>,
    pub text: Option<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub reply_to: Vec<String>,
    pub idempotency_key: Option<String>,
}

/// The API key, if one was given: the explicit value first, then the
/// environment. `None` means send with the login instead.
///
/// `smb mail send` already reads the variable through clap, so the fallback
/// mostly serves the MCP tool, which has no flags to read.
pub fn resolve_api_key(explicit: Option<String>) -> Option<String> {
    explicit
        .filter(|key| !key.trim().is_empty())
        .or_else(|| std::env::var(API_KEY_ENV).ok())
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
}

/// What either route answers.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum SentMail {
    Api(Box<EmailMessage>),
    Inbox(MailInboxSendReceipt),
}

/// Send with the API key when there is one, and with the login otherwise.
/// `access_token` is only asked for on the login route, so a key holder does
/// not have to be signed in.
pub async fn send_mail(
    environment: Environment,
    api_key: Option<String>,
    access_token: impl FnOnce() -> Result<String>,
    email: OutboundEmail,
) -> Result<SentMail> {
    if let Some(key) = resolve_api_key(api_key) {
        let message = build_message(email)?;
        let email_client =
            EmailClient::from_credentials(environment, EmailCredentials { api_key: &key });
        return email_client
            .send(&message)
            .await
            .map(|sent| SentMail::Api(Box::new(sent)))
            .map_err(|error| anyhow!("Failed to send email: {error}"));
    }

    let from = email.from.trim().to_string();
    let message = build_inbox_message(email)?;
    let token = access_token()?;
    let apps = get_mailx_apps(environment, client(), token.clone())
        .await
        .map_err(|error| anyhow!("Failed to list your inboxes: {error}"))?;
    let inbox = find_inbox(&apps, &from)?;
    send_inbox_message(
        environment,
        client(),
        token,
        &inbox.mail_app_id,
        &inbox.id,
        message,
    )
    .await
    .map(SentMail::Inbox)
    .map_err(|error| anyhow!("Failed to send email: {error}"))
}

/// The login route takes recipients, a subject and plain text. Anything else
/// is refused here, so it is never dropped on the way.
fn build_inbox_message(email: OutboundEmail) -> Result<MailInboxMessage> {
    let unsupported: Vec<&str> = [
        ("html", non_empty_string(email.html.clone()).is_some()),
        ("cc", !non_empty(email.cc.clone()).is_empty()),
        ("bcc", !non_empty(email.bcc.clone()).is_empty()),
        ("reply_to", !non_empty(email.reply_to.clone()).is_empty()),
        (
            "idempotency_key",
            non_empty_string(email.idempotency_key.clone()).is_some(),
        ),
    ]
    .into_iter()
    .filter_map(|(name, set)| set.then_some(name))
    .collect();
    if !unsupported.is_empty() {
        return Err(anyhow!(
            "{} needs a Mail app API key. Set {API_KEY_ENV}, or send plain text without it.",
            unsupported.join(", ")
        ));
    }

    let message = build_message(email)?;
    Ok(MailInboxMessage {
        to_email: message.to.join(","),
        subject: message.subject,
        body_text: message
            .text
            .ok_or_else(|| anyhow!("A text body is required."))?,
    })
}

/// The inbox whose sender address is `from`.
fn find_inbox<'a>(apps: &'a [MailxApp], from: &str) -> Result<&'a MailxInbox> {
    let mut inboxes = apps.iter().flat_map(|app| &app.inboxes);
    if let Some(inbox) = inboxes.find(|inbox| inbox.sender_email.eq_ignore_ascii_case(from)) {
        return Ok(inbox);
    }
    let usable: Vec<&str> = apps
        .iter()
        .flat_map(|app| &app.inboxes)
        .map(|inbox| inbox.sender_email.as_str())
        .collect();
    Err(if usable.is_empty() {
        anyhow!("Your login has no inbox to send from. Set {API_KEY_ENV} to use a Mail app key.")
    } else {
        anyhow!(
            "Your login cannot send from {from}. It can send from: {}.",
            usable.join(", ")
        )
    })
}

/// Validate the parts the API requires before spending a round trip on them.
fn build_message(email: OutboundEmail) -> Result<SendEmail> {
    let from = email.from.trim().to_string();
    if from.is_empty() {
        return Err(anyhow!("A sender address is required."));
    }

    let to = non_empty(email.to);
    if to.is_empty() {
        return Err(anyhow!("At least one recipient is required."));
    }

    let html = non_empty_string(email.html);
    let text = non_empty_string(email.text);
    if html.is_none() && text.is_none() {
        return Err(anyhow!(
            "An email needs an HTML body, a text body, or both."
        ));
    }

    let mut message = SendEmail::new(from, to);

    if let Some(subject) = non_empty_string(email.subject) {
        message = message.subject(subject);
    }
    if let Some(html) = html {
        message = message.html(html);
    }
    if let Some(text) = text {
        message = message.text(text);
    }

    let cc = non_empty(email.cc);
    if !cc.is_empty() {
        message = message.cc(cc);
    }
    let bcc = non_empty(email.bcc);
    if !bcc.is_empty() {
        message = message.bcc(bcc);
    }
    let reply_to = non_empty(email.reply_to);
    if !reply_to.is_empty() {
        message = message.reply_to(reply_to);
    }

    if let Some(key) = non_empty_string(email.idempotency_key) {
        message = message.idempotency_key(key);
    }

    Ok(message)
}

fn non_empty(values: Vec<String>) -> Vec<String> {
    values
        .into_iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

fn non_empty_string(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal() -> OutboundEmail {
        OutboundEmail {
            from: "billing@example.com".to_string(),
            to: vec!["customer@acme.com".to_string()],
            text: Some("Thanks".to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn builds_a_minimal_message() {
        let message = build_message(minimal()).expect("valid message");
        assert_eq!(message.from, "billing@example.com");
        assert_eq!(message.to, vec!["customer@acme.com".to_string()]);
    }

    #[test]
    fn rejects_a_message_with_no_body() {
        let email = OutboundEmail {
            text: None,
            ..minimal()
        };
        assert!(build_message(email).is_err());
    }

    #[test]
    fn rejects_blank_recipients() {
        let email = OutboundEmail {
            to: vec!["   ".to_string()],
            ..minimal()
        };
        assert!(build_message(email).is_err());
    }

    #[test]
    fn an_explicit_key_is_used() {
        assert_eq!(
            resolve_api_key(Some("smb_mail_explicit".to_string())).as_deref(),
            Some("smb_mail_explicit")
        );
    }

    #[test]
    fn no_key_means_the_login_route() {
        // Skipped where the environment carries a key.
        if std::env::var(API_KEY_ENV).is_ok() {
            return;
        }
        assert!(resolve_api_key(Some("  ".to_string())).is_none());
        assert!(resolve_api_key(None).is_none());
    }

    #[test]
    fn the_login_route_joins_the_recipients() {
        let email = OutboundEmail {
            to: vec!["a@acme.com".to_string(), "b@acme.com".to_string()],
            ..minimal()
        };
        let message = build_inbox_message(email).expect("valid message");
        assert_eq!(message.to_email, "a@acme.com,b@acme.com");
        assert_eq!(message.body_text, "Thanks");
    }

    #[test]
    fn the_login_route_refuses_what_it_cannot_send() {
        let one = || vec!["x@acme.com".to_string()];
        let cases = [
            (
                "html",
                OutboundEmail {
                    html: Some("<p>x</p>".to_string()),
                    ..minimal()
                },
            ),
            (
                "cc",
                OutboundEmail {
                    cc: one(),
                    ..minimal()
                },
            ),
            (
                "bcc",
                OutboundEmail {
                    bcc: one(),
                    ..minimal()
                },
            ),
            (
                "reply_to",
                OutboundEmail {
                    reply_to: one(),
                    ..minimal()
                },
            ),
            (
                "idempotency_key",
                OutboundEmail {
                    idempotency_key: Some("k".to_string()),
                    ..minimal()
                },
            ),
        ];
        for (field, email) in cases {
            let error = build_inbox_message(email).expect_err(field).to_string();
            assert!(error.starts_with(field), "{error}");
        }
    }

    #[test]
    fn an_unknown_sender_lists_the_usable_ones() {
        let apps = vec![MailxApp {
            inboxes: vec![MailxInbox {
                id: "inbox".to_string(),
                mail_app_id: "app".to_string(),
                sender_email: "hello@example.com".to_string(),
            }],
        }];
        assert_eq!(
            find_inbox(&apps, "Hello@Example.com").expect("found").id,
            "inbox"
        );
        let error = find_inbox(&apps, "other@example.com")
            .expect_err("unknown")
            .to_string();
        assert!(error.contains("hello@example.com"), "{error}");
    }
}
