//! MCP tools for contact lists, broadcasts and reminder sequences.
//!
//! Importing contacts here takes no consent claim: only a person who saw where
//! people said yes can vouch for it, with `smb mail contact import`.

use super::{json_result, text_result, to_error_data, SmbMcpServer};
use crate::client;
use rmcp::{
    handler::server::wrapper::Parameters, model::CallToolResult, schemars::JsonSchema, tool,
    tool_router, ErrorData,
};
use serde::Deserialize;
use serde_json::json;
use smbcloud_mail::{audience, broadcast, sequence};
use smbcloud_model::mail::{
    MailAudienceCreate, MailBroadcastInput, MailBroadcastPurpose, MailBroadcastStatus,
    MailContactCreate, MailContactImport, MailSequenceInput, MailSequenceStatus, MailSequenceStep,
};

#[derive(Debug, Deserialize, JsonSchema)]
struct AppArgs {
    /// The mail app ID.
    app_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct IdArgs {
    id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct AudienceNewArgs {
    /// The mail app ID.
    app_id: String,
    name: String,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct AudienceArgs {
    /// The contact list ID.
    audience_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ContactAddArgs {
    /// The contact list ID.
    audience_id: String,
    email: String,
    #[serde(default)]
    first_name: Option<String>,
    #[serde(default)]
    last_name: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ContactImportArgs {
    /// The contact list ID.
    audience_id: String,
    /// One contact per line: `email,first_name,last_name`.
    text: String,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
struct BroadcastContentArgs {
    /// Sender address on the mail app's domain.
    #[serde(default)]
    from_email: Option<String>,
    #[serde(default)]
    from_name: Option<String>,
    #[serde(default)]
    subject: Option<String>,
    #[serde(default)]
    body_html: Option<String>,
    #[serde(default)]
    body_text: Option<String>,
    /// Set this only for a notice about the person's own account, such as a
    /// policy change. It is sent without consent, so it must not promote
    /// anything. The reason is stored.
    #[serde(default)]
    service_reason: Option<String>,
}

impl BroadcastContentArgs {
    fn into_input(self) -> MailBroadcastInput {
        MailBroadcastInput {
            mail_audience_id: None,
            purpose: self
                .service_reason
                .as_ref()
                .map(|_| MailBroadcastPurpose::Service),
            service_reason: self.service_reason,
            from_email: self.from_email,
            from_name: self.from_name,
            subject: self.subject,
            body_html: self.body_html,
            body_text: self.body_text,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
struct BroadcastNewArgs {
    /// The mail app ID.
    app_id: String,
    /// The contact list to send to.
    audience_id: String,
    #[serde(flatten)]
    content: BroadcastContentArgs,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct BroadcastUpdateArgs {
    /// The broadcast ID.
    id: String,
    #[serde(default)]
    audience_id: Option<String>,
    /// Turn a service notice back into marketing mail.
    #[serde(default)]
    marketing: bool,
    #[serde(flatten)]
    content: BroadcastContentArgs,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct BroadcastSendArgs {
    /// The broadcast ID.
    id: String,
    /// The `recipients` number from `mail_broadcast_check`. The send is
    /// refused if it has changed.
    expected_recipients: u64,
    /// RFC 3339 time to send at. Omit to send now.
    #[serde(default)]
    scheduled_at: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SequenceStepArgs {
    /// Minutes after enrollment, or after the email before it.
    delay_minutes: u32,
    subject: String,
    /// `{{name}}` is filled from the properties the application enrolls with.
    #[serde(default)]
    body_html: Option<String>,
    #[serde(default)]
    body_text: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum SequenceStatusArg {
    Active,
    Paused,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
struct SequenceContentArgs {
    #[serde(default)]
    name: Option<String>,
    /// Sender address on the mail app's domain.
    #[serde(default)]
    from_email: Option<String>,
    #[serde(default)]
    from_name: Option<String>,
    /// Why this is service mail the person needs, not marketing. Stored.
    #[serde(default)]
    service_reason: Option<String>,
    #[serde(default)]
    status: Option<SequenceStatusArg>,
    /// One or two emails. Replaces all of them.
    #[serde(default)]
    steps: Option<Vec<SequenceStepArgs>>,
}

impl SequenceContentArgs {
    fn into_input(self) -> MailSequenceInput {
        MailSequenceInput {
            name: self.name,
            from_email: self.from_email,
            from_name: self.from_name,
            service_reason: self.service_reason,
            status: self.status.map(|status| match status {
                SequenceStatusArg::Active => MailSequenceStatus::Active,
                SequenceStatusArg::Paused => MailSequenceStatus::Paused,
            }),
            steps: self.steps.map(|steps| {
                steps
                    .into_iter()
                    .map(|step| MailSequenceStep {
                        delay_minutes: step.delay_minutes,
                        subject: step.subject,
                        body_html: step.body_html,
                        body_text: step.body_text,
                    })
                    .collect()
            }),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SequenceNewArgs {
    /// The mail app ID.
    app_id: String,
    #[serde(flatten)]
    content: SequenceContentArgs,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SequenceUpdateArgs {
    /// The sequence ID.
    id: String,
    #[serde(flatten)]
    content: SequenceContentArgs,
}

#[tool_router(router = mail_marketing_tool_router, vis = "pub(super)")]
impl SmbMcpServer {
    #[tool(
        description = "List a Mail app's contact lists as a JSON array.",
        annotations(title = "List Contact Lists", read_only_hint = true)
    )]
    async fn mail_audience_list(
        &self,
        Parameters(args): Parameters<AppArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let audiences = audience::get_audiences(self.environment, client(), token, args.app_id)
            .await
            .map_err(to_error_data)?;
        json_result(&audiences)
    }

    #[tool(
        description = "Create a contact list under a Mail app.",
        annotations(
            title = "Create Contact List",
            read_only_hint = false,
            destructive_hint = false
        )
    )]
    async fn mail_audience_new(
        &self,
        Parameters(args): Parameters<AudienceNewArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let new = MailAudienceCreate {
            name: args.name,
            description: args.description,
        };
        let created =
            audience::create_audience(self.environment, client(), token, args.app_id, new)
                .await
                .map_err(to_error_data)?;
        json_result(&created)
    }

    #[tool(
        description = "Delete a contact list and every contact on it. Irreversible.",
        annotations(
            title = "Delete Contact List",
            read_only_hint = false,
            destructive_hint = true
        )
    )]
    async fn mail_audience_delete(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        audience::delete_audience(self.environment, client(), token, args.id)
            .await
            .map_err(to_error_data)?;
        text_result("Contact list deleted.")
    }

    #[tool(
        description = "List the contacts on a list, with whether each said yes to marketing \
                       mail (`consent_status` 0 unknown, 1 granted, 2 withdrawn).",
        annotations(title = "List Contacts", read_only_hint = true)
    )]
    async fn mail_contact_list(
        &self,
        Parameters(args): Parameters<AudienceArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let contacts = audience::get_contacts(self.environment, client(), token, args.audience_id)
            .await
            .map_err(to_error_data)?;
        json_result(&contacts)
    }

    #[tool(
        description = "Add one contact to a list. They get no marketing mail until they say yes.",
        annotations(
            title = "Add Contact",
            read_only_hint = false,
            destructive_hint = false
        )
    )]
    async fn mail_contact_add(
        &self,
        Parameters(args): Parameters<ContactAddArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let new = MailContactCreate {
            email: args.email,
            first_name: args.first_name,
            last_name: args.last_name,
        };
        let created =
            audience::create_contact(self.environment, client(), token, args.audience_id, new)
                .await
                .map_err(to_error_data)?;
        json_result(&created)
    }

    #[tool(
        description = "Add many contacts to a list. None of them count as having said yes to \
                       marketing mail.",
        annotations(
            title = "Import Contacts",
            read_only_hint = false,
            destructive_hint = false
        )
    )]
    async fn mail_contact_import(
        &self,
        Parameters(args): Parameters<ContactImportArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let import = MailContactImport {
            text: args.text,
            consent_source: None,
            consented_at: None,
        };
        let result =
            audience::import_contacts(self.environment, client(), token, args.audience_id, import)
                .await
                .map_err(to_error_data)?;
        json_result(&result)
    }

    #[tool(
        description = "Remove a contact from its list.",
        annotations(
            title = "Remove Contact",
            read_only_hint = false,
            destructive_hint = true
        )
    )]
    async fn mail_contact_delete(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        audience::delete_contact(self.environment, client(), token, args.id)
            .await
            .map_err(to_error_data)?;
        text_result("Contact removed.")
    }

    #[tool(
        description = "List a Mail app's broadcasts as a JSON array. `status` is 0 draft, \
                       1 scheduled, 2 queued, 3 sending, 4 sent, 5 canceled, 6 failed.",
        annotations(title = "List Broadcasts", read_only_hint = true)
    )]
    async fn mail_broadcast_list(
        &self,
        Parameters(args): Parameters<AppArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let broadcasts = broadcast::get_broadcasts(self.environment, client(), token, args.app_id)
            .await
            .map_err(to_error_data)?;
        json_result(&broadcasts)
    }

    #[tool(
        description = "Show a broadcast, with delivery numbers once it has gone out.",
        annotations(title = "Show Broadcast", read_only_hint = true)
    )]
    async fn mail_broadcast_show(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let found =
            broadcast::get_broadcast(self.environment, client(), token.clone(), args.id.clone())
                .await
                .map_err(to_error_data)?;
        let metrics = if matches!(
            found.status,
            MailBroadcastStatus::Draft | MailBroadcastStatus::Scheduled
        ) {
            None
        } else {
            Some(
                broadcast::get_metrics(self.environment, client(), token, args.id)
                    .await
                    .map_err(to_error_data)?,
            )
        };
        json_result(&json!({ "broadcast": found, "metrics": metrics }))
    }

    #[tool(
        description = "Save a broadcast draft. Nothing is sent.",
        annotations(
            title = "Create Broadcast Draft",
            read_only_hint = false,
            destructive_hint = false
        )
    )]
    async fn mail_broadcast_new(
        &self,
        Parameters(args): Parameters<BroadcastNewArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let mut input = args.content.into_input();
        input.mail_audience_id = Some(args.audience_id);
        let created =
            broadcast::create_broadcast(self.environment, client(), token, args.app_id, input)
                .await
                .map_err(to_error_data)?;
        json_result(&created)
    }

    #[tool(
        description = "Change a draft or scheduled broadcast. Only the fields you pass change.",
        annotations(
            title = "Update Broadcast",
            read_only_hint = false,
            destructive_hint = true
        )
    )]
    async fn mail_broadcast_update(
        &self,
        Parameters(args): Parameters<BroadcastUpdateArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let mut input = args.content.into_input();
        input.mail_audience_id = args.audience_id;
        if args.marketing {
            input.purpose = Some(MailBroadcastPurpose::Marketing);
        }
        let updated =
            broadcast::update_broadcast(self.environment, client(), token, args.id, input)
                .await
                .map_err(to_error_data)?;
        json_result(&updated)
    }

    #[tool(
        description = "Show how many people would get a broadcast, how many are skipped and \
                       why, and the email as they would see it. Sends nothing.",
        annotations(title = "Check Broadcast", read_only_hint = true)
    )]
    async fn mail_broadcast_check(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let audience = broadcast::get_audience_summary(
            self.environment,
            client(),
            token.clone(),
            args.id.clone(),
        )
        .await
        .map_err(to_error_data)?;
        let preview = broadcast::get_preview(self.environment, client(), token, args.id)
            .await
            .map_err(to_error_data)?;
        json_result(&json!({ "audience": audience, "preview": preview }))
    }

    #[tool(
        description = "Send a broadcast to the signed-in user only, as a test.",
        annotations(
            title = "Send Test Broadcast",
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = true
        )
    )]
    async fn mail_broadcast_test(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let receipt = broadcast::send_test(self.environment, client(), token, args.id)
            .await
            .map_err(to_error_data)?;
        json_result(&receipt)
    }

    #[tool(
        description = "Send or schedule a broadcast to its whole list. It cannot be taken \
                       back once sent. Run `mail_broadcast_check` first, show the user the \
                       count and the email, and call this only after they say to send.",
        annotations(
            title = "Send Broadcast",
            read_only_hint = false,
            destructive_hint = true,
            open_world_hint = true
        )
    )]
    async fn mail_broadcast_send(
        &self,
        Parameters(args): Parameters<BroadcastSendArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let queued = broadcast::send_broadcast(
            self.environment,
            client(),
            token,
            args.id,
            args.expected_recipients,
            args.scheduled_at,
        )
        .await
        .map_err(to_error_data)?;
        json_result(&queued)
    }

    #[tool(
        description = "Stop a scheduled or sending broadcast. Mail already sent stays sent.",
        annotations(
            title = "Cancel Broadcast",
            read_only_hint = false,
            destructive_hint = true
        )
    )]
    async fn mail_broadcast_cancel(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let canceled = broadcast::cancel_broadcast(self.environment, client(), token, args.id)
            .await
            .map_err(to_error_data)?;
        json_result(&canceled)
    }

    #[tool(
        description = "Delete a draft or scheduled broadcast.",
        annotations(
            title = "Delete Broadcast",
            read_only_hint = false,
            destructive_hint = true
        )
    )]
    async fn mail_broadcast_delete(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        broadcast::delete_broadcast(self.environment, client(), token, args.id)
            .await
            .map_err(to_error_data)?;
        text_result("Broadcast deleted.")
    }

    #[tool(
        description = "List a Mail app's reminder sequences with their emails. `status` is \
                       0 active, 1 paused.",
        annotations(title = "List Sequences", read_only_hint = true)
    )]
    async fn mail_sequence_list(
        &self,
        Parameters(args): Parameters<AppArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let sequences = sequence::get_sequences(self.environment, client(), token, args.app_id)
            .await
            .map_err(to_error_data)?;
        json_result(&sequences)
    }

    #[tool(
        description = "Create a sequence of one or two service emails that an application \
                       enrolls people into, such as reminders to confirm an address. Not for \
                       marketing.",
        annotations(
            title = "Create Sequence",
            read_only_hint = false,
            destructive_hint = false
        )
    )]
    async fn mail_sequence_new(
        &self,
        Parameters(args): Parameters<SequenceNewArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let created = sequence::create_sequence(
            self.environment,
            client(),
            token,
            args.app_id,
            args.content.into_input(),
        )
        .await
        .map_err(to_error_data)?;
        json_result(&created)
    }

    #[tool(
        description = "Change, pause or resume a sequence. Only the fields you pass change. \
                       An active sequence sends to enrolled people on its own.",
        annotations(
            title = "Update Sequence",
            read_only_hint = false,
            destructive_hint = true,
            open_world_hint = true
        )
    )]
    async fn mail_sequence_update(
        &self,
        Parameters(args): Parameters<SequenceUpdateArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        let updated = sequence::update_sequence(
            self.environment,
            client(),
            token,
            args.id,
            args.content.into_input(),
        )
        .await
        .map_err(to_error_data)?;
        json_result(&updated)
    }

    #[tool(
        description = "Delete a sequence and everyone's place in it. Irreversible.",
        annotations(
            title = "Delete Sequence",
            read_only_hint = false,
            destructive_hint = true
        )
    )]
    async fn mail_sequence_delete(
        &self,
        Parameters(args): Parameters<IdArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let token = self.access_token()?;
        sequence::delete_sequence(self.environment, client(), token, args.id)
            .await
            .map_err(to_error_data)?;
        text_result("Sequence deleted.")
    }
}
