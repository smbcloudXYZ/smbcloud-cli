use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "List your mail apps.")]
    List {
        #[clap(long)]
        project_id: Option<String>,
    },
    #[clap(about = "Show a mail app.")]
    Show {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Create a mail app.")]
    New {
        #[clap(long, required = true)]
        name: String,
        #[clap(long, required = true)]
        domain: String,
        #[clap(long)]
        project_id: Option<String>,
        #[clap(long)]
        aws_region: Option<String>,
    },
    #[clap(about = "Update a mail app.")]
    Update {
        #[clap(long, required = true)]
        id: String,
        #[clap(long)]
        name: Option<String>,
        #[clap(long)]
        domain: Option<String>,
        #[clap(long)]
        aws_region: Option<String>,
        /// Who sends the marketing mail, printed at its foot.
        #[clap(long)]
        sender_legal_name: Option<String>,
        /// Their postal address, printed at the foot too.
        #[clap(long)]
        sender_postal_address: Option<String>,
    },
    #[clap(about = "Delete a mail app.")]
    Delete {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Send an email from a verified domain, with your login or an API key.")]
    Send {
        /// Sender address: one of your inboxes, or any address on the API key's domain.
        #[clap(long, required = true)]
        from: String,
        /// Recipient address. Repeat for several recipients.
        #[clap(long, required = true)]
        to: Vec<String>,
        /// Subject line.
        #[clap(long)]
        subject: Option<String>,
        /// HTML body. At least one of --html or --text is required.
        #[clap(long)]
        html: Option<String>,
        /// Plain-text body. At least one of --html or --text is required.
        #[clap(long)]
        text: Option<String>,
        /// Copy recipient. Repeat for several.
        #[clap(long)]
        cc: Vec<String>,
        /// Blind copy recipient. Repeat for several.
        #[clap(long)]
        bcc: Vec<String>,
        /// Address replies should go to. Repeat for several.
        #[clap(long)]
        reply_to: Vec<String>,
        /// Reuse a key to make a retry safe: the original message comes back
        /// instead of a second send.
        #[clap(long)]
        idempotency_key: Option<String>,
        /// Mail app API key (`smb_mail_…`), or SMB_MAIL_API_KEY. Without one your login
        /// sends plain text; --html, --cc, --bcc, --reply-to and --idempotency-key need it.
        #[clap(long, env = "SMB_MAIL_API_KEY", hide_env_values = true)]
        api_key: Option<String>,
    },
    #[clap(about = "Manage mail inbox routes.")]
    Inbox {
        #[clap(subcommand)]
        command: InboxCommands,
    },
    #[clap(about = "Inspect inbound mail messages.")]
    Message {
        #[clap(subcommand)]
        command: MessageCommands,
    },
    #[clap(about = "Manage contact lists for broadcasts.")]
    Audience {
        #[clap(subcommand)]
        command: AudienceCommands,
    },
    #[clap(about = "Manage the contacts on a list.")]
    Contact {
        #[clap(subcommand)]
        command: ContactCommands,
    },
    #[clap(about = "Write, check and send email to a list.")]
    Broadcast {
        #[clap(subcommand)]
        command: BroadcastCommands,
    },
    #[clap(about = "Manage reminder sequences.")]
    Sequence {
        #[clap(subcommand)]
        command: SequenceCommands,
    },
}

#[derive(Subcommand)]
pub enum AudienceCommands {
    #[clap(about = "List a mail app's contact lists.")]
    List {
        #[clap(long, required = true)]
        app_id: String,
    },
    #[clap(about = "Create a contact list.")]
    New {
        #[clap(long, required = true)]
        app_id: String,
        #[clap(long, required = true)]
        name: String,
        #[clap(long)]
        description: Option<String>,
    },
    #[clap(about = "Delete a contact list and its contacts.")]
    Delete {
        #[clap(long, required = true)]
        id: String,
    },
}

#[derive(Subcommand)]
pub enum ContactCommands {
    #[clap(about = "List the contacts on a list.")]
    List {
        #[clap(long, required = true)]
        audience_id: String,
    },
    #[clap(about = "Add one contact. They get no marketing mail until they say yes.")]
    Add {
        #[clap(long, required = true)]
        audience_id: String,
        #[clap(long, required = true)]
        email: String,
        #[clap(long)]
        first_name: Option<String>,
        #[clap(long)]
        last_name: Option<String>,
    },
    #[clap(about = "Import contacts from a file of `email,first_name,last_name` lines.")]
    Import {
        #[clap(long, required = true)]
        audience_id: String,
        #[clap(long, required = true)]
        file: PathBuf,
        /// Where these people said yes to marketing mail. Needs --consented-at.
        #[clap(long, requires = "consented_at")]
        consent_source: Option<String>,
        /// When they had said yes, as a date or RFC 3339 time. Needs --consent-source.
        #[clap(long, requires = "consent_source")]
        consented_at: Option<String>,
    },
    #[clap(about = "Remove a contact from its list.")]
    Delete {
        #[clap(long, required = true)]
        id: String,
    },
}

#[derive(clap::Args)]
pub struct BroadcastFields {
    /// Sender address on the mail app's domain.
    #[clap(long)]
    pub from: Option<String>,
    /// Sender name shown next to the address.
    #[clap(long)]
    pub from_name: Option<String>,
    #[clap(long)]
    pub subject: Option<String>,
    #[clap(long, conflicts_with = "html_file")]
    pub html: Option<String>,
    /// Read the HTML body from a file.
    #[clap(long)]
    pub html_file: Option<PathBuf>,
    #[clap(long, conflicts_with = "text_file")]
    pub text: Option<String>,
    /// Read the plain-text body from a file.
    #[clap(long)]
    pub text_file: Option<PathBuf>,
    /// Make it a service notice about the person's own account, and say why.
    /// It needs no consent, so it must not promote anything.
    #[clap(long)]
    pub service_reason: Option<String>,
}

#[derive(Subcommand)]
pub enum BroadcastCommands {
    #[clap(about = "List a mail app's broadcasts.")]
    List {
        #[clap(long, required = true)]
        app_id: String,
    },
    #[clap(about = "Show a broadcast, with delivery numbers once it has gone out.")]
    Show {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Save a draft. Nothing is sent.")]
    New {
        #[clap(long, required = true)]
        app_id: String,
        #[clap(long, required = true)]
        audience_id: String,
        #[clap(flatten)]
        fields: BroadcastFields,
    },
    #[clap(about = "Change a draft or scheduled broadcast.")]
    Update {
        #[clap(long, required = true)]
        id: String,
        #[clap(long)]
        audience_id: Option<String>,
        /// Turn a service notice back into marketing mail.
        #[clap(long, conflicts_with = "service_reason")]
        marketing: bool,
        #[clap(flatten)]
        fields: BroadcastFields,
    },
    #[clap(about = "Show who would get it, who would not, and what they would see.")]
    Check {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Send the broadcast to yourself only.")]
    Test {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Send it, or schedule it with --at. Asks first.")]
    Send {
        #[clap(long, required = true)]
        id: String,
        /// RFC 3339 time, for example 2027-01-05T09:00:00+01:00.
        #[clap(long)]
        at: Option<String>,
        /// Send without asking, if this is how many would get it. See `check`.
        #[clap(long)]
        recipients: Option<u64>,
    },
    #[clap(about = "Stop a scheduled or sending broadcast.")]
    Cancel {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Delete a draft or scheduled broadcast.")]
    Delete {
        #[clap(long, required = true)]
        id: String,
    },
}

#[derive(Subcommand)]
pub enum SequenceCommands {
    #[clap(about = "List a mail app's sequences.")]
    List {
        #[clap(long, required = true)]
        app_id: String,
    },
    #[clap(about = "Show a sequence and its emails, as JSON.")]
    Show {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Create a sequence from a JSON file.")]
    New {
        #[clap(long, required = true)]
        app_id: String,
        /// `name`, `from_email`, `from_name`, `service_reason` and one or two
        /// `steps`, each with `delay_minutes`, `subject`, `body_html` or `body_text`.
        #[clap(long, required = true)]
        file: PathBuf,
    },
    #[clap(about = "Change a sequence with the keys in a JSON file.")]
    Update {
        #[clap(long, required = true)]
        id: String,
        #[clap(long, required = true)]
        file: PathBuf,
    },
    #[clap(about = "Stop a sequence from sending until it is resumed.")]
    Pause {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Let a paused sequence send again.")]
    Resume {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Delete a sequence and everyone's place in it.")]
    Delete {
        #[clap(long, required = true)]
        id: String,
    },
}

#[derive(Subcommand)]
pub enum InboxCommands {
    #[clap(about = "Create a mail inbox route.")]
    New {
        #[clap(long, required = true)]
        app_id: String,
        #[clap(long, required = true)]
        local_part: String,
        #[clap(long, required = true)]
        forward_to: String,
        #[clap(long)]
        sender_email: Option<String>,
    },
    #[clap(about = "Update a mail inbox route.")]
    Update {
        #[clap(long, required = true)]
        app_id: String,
        #[clap(long, required = true)]
        id: String,
        #[clap(long)]
        local_part: Option<String>,
        #[clap(long)]
        forward_to: Option<String>,
        #[clap(long)]
        sender_email: Option<String>,
    },
    #[clap(about = "Delete a mail inbox route.")]
    Delete {
        #[clap(long, required = true)]
        app_id: String,
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Send a test email for a mail inbox route.")]
    Test {
        #[clap(long, required = true)]
        app_id: String,
        #[clap(long, required = true)]
        id: String,
        #[clap(long)]
        recipient_email: Option<String>,
        #[clap(long)]
        subject: Option<String>,
        #[clap(long)]
        body: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum MessageCommands {
    #[clap(about = "List inbound mail messages for an inbox.")]
    List {
        #[clap(long, required = true)]
        app_id: String,
        #[clap(long, required = true)]
        inbox_id: String,
        #[clap(long, default_value_t = 10)]
        limit: u32,
    },
    #[clap(about = "Show one inbound mail message.")]
    Show {
        #[clap(long, required = true)]
        app_id: String,
        #[clap(long, required = true)]
        inbox_id: String,
        #[clap(long, required = true)]
        id: String,
    },
}
