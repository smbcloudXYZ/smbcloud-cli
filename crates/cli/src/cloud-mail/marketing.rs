//! `smb mail audience`, `contact`, `broadcast` and `sequence`.

use crate::{
    ci::is_ci,
    cli::CommandResult,
    client,
    mail::{
        cli::{
            AudienceCommands, BroadcastCommands, BroadcastFields, ContactCommands, SequenceCommands,
        },
        process::{api_error, done_result, normalize_optional, normalize_required},
    },
    token::get_smb_token::get_smb_token,
    ui::prompt::{confirm, confirm_delete},
};
use anyhow::{anyhow, Context, Result};
use console::style;
use smbcloud_mail::{audience, broadcast, sequence};
use smbcloud_model::mail::{
    MailAudienceCreate, MailBroadcast, MailBroadcastAudienceSummary, MailBroadcastInput,
    MailBroadcastPurpose, MailBroadcastStatus, MailContactCreate, MailContactImport, MailSequence,
    MailSequenceInput, MailSequenceStatus,
};
use smbcloud_network::environment::Environment;
use std::path::{Path, PathBuf};

pub(crate) async fn process_audience(
    env: Environment,
    command: AudienceCommands,
) -> Result<CommandResult> {
    let token = get_smb_token(env)?;
    match command {
        AudienceCommands::List { app_id } => {
            let app_id = normalize_required("mail app id", app_id)?;
            let audiences = audience::get_audiences(env, client(), token, app_id)
                .await
                .map_err(api_error)?;
            for found in &audiences {
                println!(
                    "{} {} contacts={}",
                    found.id,
                    style(&found.name).bold(),
                    found.contacts_count
                );
            }
            Ok(done_result(if audiences.is_empty() {
                "No contact lists yet."
            } else {
                "Done."
            }))
        }
        AudienceCommands::New {
            app_id,
            name,
            description,
        } => {
            let app_id = normalize_required("mail app id", app_id)?;
            let new = MailAudienceCreate {
                name: normalize_required("name", name)?,
                description: normalize_optional(description),
            };
            let created = audience::create_audience(env, client(), token, app_id, new)
                .await
                .map_err(api_error)?;
            println!("{} {}", created.id, style(&created.name).bold());
            Ok(done_result("Contact list created."))
        }
        AudienceCommands::Delete { id } => {
            let id = normalize_required("audience id", id)?;
            if !confirm_delete(
                "Deleting a contact list",
                "Delete this list and every contact on it?",
            )? {
                return Ok(done_result("Nothing deleted."));
            }
            audience::delete_audience(env, client(), token, id)
                .await
                .map_err(api_error)?;
            Ok(done_result("Contact list deleted."))
        }
    }
}

pub(crate) async fn process_contact(
    env: Environment,
    command: ContactCommands,
) -> Result<CommandResult> {
    let token = get_smb_token(env)?;
    match command {
        ContactCommands::List { audience_id } => {
            let audience_id = normalize_required("audience id", audience_id)?;
            let contacts = audience::get_contacts(env, client(), token, audience_id)
                .await
                .map_err(api_error)?;
            for contact in &contacts {
                let state = if contact.unsubscribed_at.is_some() {
                    "unsubscribed".to_string()
                } else {
                    format!("consent={}", contact.consent_status)
                };
                println!("{} {} {}", contact.id, contact.email, state);
            }
            Ok(done_result(if contacts.is_empty() {
                "No contacts on this list."
            } else {
                "Done."
            }))
        }
        ContactCommands::Add {
            audience_id,
            email,
            first_name,
            last_name,
        } => {
            let audience_id = normalize_required("audience id", audience_id)?;
            let new = MailContactCreate {
                email: normalize_required("email", email)?,
                first_name: normalize_optional(first_name),
                last_name: normalize_optional(last_name),
            };
            let created = audience::create_contact(env, client(), token, audience_id, new)
                .await
                .map_err(api_error)?;
            println!("{} {}", created.id, created.email);
            Ok(done_result("Contact added."))
        }
        ContactCommands::Import {
            audience_id,
            file,
            consent_source,
            consented_at,
        } => {
            let audience_id = normalize_required("audience id", audience_id)?;
            let import = MailContactImport {
                text: read_file(&file)?,
                consent_source: normalize_optional(consent_source),
                consented_at: normalize_optional(consented_at),
            };
            let result = audience::import_contacts(env, client(), token, audience_id, import)
                .await
                .map_err(api_error)?;
            println!(
                "Imported {}, skipped {}, invalid {}.",
                result.created, result.skipped, result.invalid
            );
            Ok(done_result("Import finished."))
        }
        ContactCommands::Delete { id } => {
            let id = normalize_required("contact id", id)?;
            if !confirm_delete("Removing a contact", "Remove this contact from its list?")? {
                return Ok(done_result("Nothing removed."));
            }
            audience::delete_contact(env, client(), token, id)
                .await
                .map_err(api_error)?;
            Ok(done_result("Contact removed."))
        }
    }
}

pub(crate) async fn process_broadcast(
    env: Environment,
    command: BroadcastCommands,
) -> Result<CommandResult> {
    let token = get_smb_token(env)?;
    match command {
        BroadcastCommands::List { app_id } => {
            let app_id = normalize_required("mail app id", app_id)?;
            let broadcasts = broadcast::get_broadcasts(env, client(), token, app_id)
                .await
                .map_err(api_error)?;
            for found in &broadcasts {
                println!(
                    "{} [{}] {} {}",
                    found.id,
                    found.status,
                    found.purpose,
                    style(&found.subject).bold()
                );
            }
            Ok(done_result(if broadcasts.is_empty() {
                "No broadcasts yet."
            } else {
                "Done."
            }))
        }
        BroadcastCommands::Show { id } => {
            let id = normalize_required("broadcast id", id)?;
            let found = broadcast::get_broadcast(env, client(), token.clone(), id.clone())
                .await
                .map_err(api_error)?;
            print_broadcast(&found);
            if !matches!(
                found.status,
                MailBroadcastStatus::Draft | MailBroadcastStatus::Scheduled
            ) {
                let numbers = broadcast::get_metrics(env, client(), token, id)
                    .await
                    .map_err(api_error)?;
                println!(
                    "Sent {} of {}, delivered {}, bounced {}, complained {}, skipped {}, failed {}.",
                    numbers.sent,
                    numbers.recipients,
                    numbers.delivered,
                    numbers.bounced,
                    numbers.complained,
                    numbers.skipped,
                    numbers.failed
                );
            }
            Ok(done_result("Done."))
        }
        BroadcastCommands::New {
            app_id,
            audience_id,
            fields,
        } => {
            let app_id = normalize_required("mail app id", app_id)?;
            let mut input = broadcast_input(fields)?;
            input.mail_audience_id = Some(normalize_required("audience id", audience_id)?);
            let created = broadcast::create_broadcast(env, client(), token, app_id, input)
                .await
                .map_err(api_error)?;
            print_broadcast(&created);
            Ok(done_result("Draft saved. Nothing has been sent."))
        }
        BroadcastCommands::Update {
            id,
            audience_id,
            marketing,
            fields,
        } => {
            let id = normalize_required("broadcast id", id)?;
            let mut input = broadcast_input(fields)?;
            input.mail_audience_id = normalize_optional(audience_id);
            if marketing {
                input.purpose = Some(MailBroadcastPurpose::Marketing);
            }
            let updated = broadcast::update_broadcast(env, client(), token, id, input)
                .await
                .map_err(api_error)?;
            print_broadcast(&updated);
            Ok(done_result("Broadcast updated."))
        }
        BroadcastCommands::Check { id } => {
            let id = normalize_required("broadcast id", id)?;
            let summary = broadcast::get_audience_summary(env, client(), token.clone(), id.clone())
                .await
                .map_err(api_error)?;
            let preview = broadcast::get_preview(env, client(), token, id)
                .await
                .map_err(api_error)?;
            println!("From: {}", preview.from);
            println!("Subject: {}", preview.subject);
            println!(
                "\n{}\n",
                preview.text.or(preview.html).unwrap_or_default().trim_end()
            );
            println!("{}", describe_audience(&summary));
            Ok(done_result("Nothing has been sent."))
        }
        BroadcastCommands::Test { id } => {
            let id = normalize_required("broadcast id", id)?;
            let receipt = broadcast::send_test(env, client(), token, id)
                .await
                .map_err(api_error)?;
            println!("Test sent to {}.", receipt.sent_to);
            Ok(done_result("Done."))
        }
        BroadcastCommands::Send { id, at, recipients } => {
            let id = normalize_required("broadcast id", id)?;
            let expected = match recipients {
                Some(count) => count,
                None => {
                    // A send cannot be taken back, so CI has to name the count.
                    if is_ci() {
                        return Err(anyhow!(
                            "Pass --recipients with the number `smb mail broadcast check` reports."
                        ));
                    }
                    let summary =
                        broadcast::get_audience_summary(env, client(), token.clone(), id.clone())
                            .await
                            .map_err(api_error)?;
                    println!("{}", describe_audience(&summary));
                    if !confirm(&format!("Send to {} people?", summary.recipients), false)? {
                        return Ok(done_result("Nothing sent."));
                    }
                    summary.recipients
                }
            };
            let queued = broadcast::send_broadcast(
                env,
                client(),
                token,
                id,
                expected,
                normalize_optional(at),
            )
            .await
            .map_err(api_error)?;
            print_broadcast(&queued);
            Ok(done_result(
                if queued.status == MailBroadcastStatus::Scheduled {
                    "Scheduled."
                } else {
                    "Queued for sending."
                },
            ))
        }
        BroadcastCommands::Cancel { id } => {
            let id = normalize_required("broadcast id", id)?;
            let canceled = broadcast::cancel_broadcast(env, client(), token, id)
                .await
                .map_err(api_error)?;
            print_broadcast(&canceled);
            Ok(done_result("Broadcast canceled."))
        }
        BroadcastCommands::Delete { id } => {
            let id = normalize_required("broadcast id", id)?;
            if !confirm_delete("Deleting a broadcast", "Delete this broadcast?")? {
                return Ok(done_result("Nothing deleted."));
            }
            broadcast::delete_broadcast(env, client(), token, id)
                .await
                .map_err(api_error)?;
            Ok(done_result("Broadcast deleted."))
        }
    }
}

pub(crate) async fn process_sequence(
    env: Environment,
    command: SequenceCommands,
) -> Result<CommandResult> {
    let token = get_smb_token(env)?;
    match command {
        SequenceCommands::List { app_id } => {
            let app_id = normalize_required("mail app id", app_id)?;
            let sequences = sequence::get_sequences(env, client(), token, app_id)
                .await
                .map_err(api_error)?;
            for found in &sequences {
                print_sequence_line(found);
            }
            Ok(done_result(if sequences.is_empty() {
                "No sequences yet."
            } else {
                "Done."
            }))
        }
        SequenceCommands::Show { id } => {
            let id = normalize_required("sequence id", id)?;
            let found = sequence::get_sequence(env, client(), token, id)
                .await
                .map_err(api_error)?;
            println!("{}", serde_json::to_string_pretty(&found)?);
            Ok(done_result("Done."))
        }
        SequenceCommands::New { app_id, file } => {
            let app_id = normalize_required("mail app id", app_id)?;
            let input = sequence_input(&file)?;
            let created = sequence::create_sequence(env, client(), token, app_id, input)
                .await
                .map_err(api_error)?;
            print_sequence_line(&created);
            Ok(done_result("Sequence created."))
        }
        SequenceCommands::Update { id, file } => {
            let id = normalize_required("sequence id", id)?;
            let input = sequence_input(&file)?;
            update_sequence(env, token, id, input, "Sequence updated.").await
        }
        SequenceCommands::Pause { id } => {
            let id = normalize_required("sequence id", id)?;
            let input = status_input(MailSequenceStatus::Paused);
            update_sequence(env, token, id, input, "Sequence paused.").await
        }
        SequenceCommands::Resume { id } => {
            let id = normalize_required("sequence id", id)?;
            let input = status_input(MailSequenceStatus::Active);
            update_sequence(env, token, id, input, "Sequence resumed.").await
        }
        SequenceCommands::Delete { id } => {
            let id = normalize_required("sequence id", id)?;
            if !confirm_delete(
                "Deleting a sequence",
                "Delete this sequence? People enrolled in it get nothing more.",
            )? {
                return Ok(done_result("Nothing deleted."));
            }
            sequence::delete_sequence(env, client(), token, id)
                .await
                .map_err(api_error)?;
            Ok(done_result("Sequence deleted."))
        }
    }
}

async fn update_sequence(
    env: Environment,
    token: String,
    id: String,
    input: MailSequenceInput,
    done: &str,
) -> Result<CommandResult> {
    let updated = sequence::update_sequence(env, client(), token, id, input)
        .await
        .map_err(api_error)?;
    print_sequence_line(&updated);
    Ok(done_result(done))
}

fn status_input(status: MailSequenceStatus) -> MailSequenceInput {
    MailSequenceInput {
        status: Some(status),
        ..Default::default()
    }
}

fn sequence_input(path: &Path) -> Result<MailSequenceInput> {
    serde_json::from_str(&read_file(path)?)
        .with_context(|| format!("{} is not a sequence file", path.display()))
}

fn read_file(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("Could not read {}", path.display()))
}

fn body(inline: Option<String>, file: Option<PathBuf>) -> Result<Option<String>> {
    match file {
        Some(path) => read_file(&path).map(Some),
        None => Ok(inline),
    }
}

fn broadcast_input(fields: BroadcastFields) -> Result<MailBroadcastInput> {
    let service_reason = normalize_optional(fields.service_reason);
    Ok(MailBroadcastInput {
        mail_audience_id: None,
        purpose: service_reason
            .as_ref()
            .map(|_| MailBroadcastPurpose::Service),
        service_reason,
        from_email: normalize_optional(fields.from),
        from_name: normalize_optional(fields.from_name),
        subject: normalize_optional(fields.subject),
        body_html: body(fields.html, fields.html_file)?,
        body_text: body(fields.text, fields.text_file)?,
    })
}

pub(crate) fn describe_audience(summary: &MailBroadcastAudienceSummary) -> String {
    let skipped = [
        (summary.skipped.no_consent, "never said yes"),
        (summary.skipped.unsubscribed, "unsubscribed"),
        (summary.skipped.suppressed, "bounced, complained or blocked"),
    ]
    .iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, why)| format!("{count} {why}"))
    .collect::<Vec<_>>()
    .join(", ");

    if skipped.is_empty() {
        format!("{} people would get this.", summary.recipients)
    } else {
        format!(
            "{} people would get this. Skipped: {skipped}.",
            summary.recipients
        )
    }
}

fn print_broadcast(broadcast: &MailBroadcast) {
    println!("ID: {}", broadcast.id);
    println!("Subject: {}", broadcast.subject);
    println!("From: {}", broadcast.from_email);
    println!("Kind: {}", broadcast.purpose);
    println!("Status: {}", broadcast.status);
    if let Some(scheduled_at) = broadcast.scheduled_at {
        println!("Scheduled: {scheduled_at}");
    }
    if let Some(sent_at) = broadcast.sent_at {
        println!("Sent: {sent_at}");
    }
}

fn print_sequence_line(sequence: &MailSequence) {
    println!(
        "{} [{}] {} emails={}",
        sequence.id,
        sequence.status,
        style(&sequence.name).bold(),
        sequence.steps.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use smbcloud_model::mail::MailBroadcastSkipped;

    #[test]
    fn audience_line_names_only_the_reasons_that_apply() {
        let summary = MailBroadcastAudienceSummary {
            recipients: 2,
            skipped: MailBroadcastSkipped {
                no_consent: 1,
                unsubscribed: 0,
                suppressed: 3,
            },
        };

        assert_eq!(
            describe_audience(&summary),
            "2 people would get this. Skipped: 1 never said yes, 3 bounced, complained or blocked."
        );
    }

    #[test]
    fn a_service_reason_makes_the_draft_a_service_notice() -> Result<()> {
        let input = broadcast_input(BroadcastFields {
            from: None,
            from_name: None,
            subject: None,
            html: None,
            html_file: None,
            text: None,
            text_file: None,
            service_reason: Some("Policy change".to_string()),
        })?;

        assert_eq!(input.purpose, Some(MailBroadcastPurpose::Service));
        Ok(())
    }
}
