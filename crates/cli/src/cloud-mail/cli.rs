use clap::Subcommand;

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
    #[clap(
        about = "Show the DNS records a mail app's domain needs and check them.",
        long_about = "Lists the records a mail app's domain needs (inbound MX, SES verification TXT, \
                      DKIM CNAMEs, optional SPF and DMARC) and checks each against the domain's own \
                      nameservers and public DNS: present, propagating, missing, wrong or unknown. \
                      An existing MX, SPF or DMARC record is reported, never replaced. With \
                      --publish, missing records are added where the registrar has a DNS API."
    )]
    Dns {
        #[clap(long, required = true)]
        id: String,
        /// Add the missing records, for a domain bought through smbCloud whose registrar allows it.
        #[clap(long)]
        publish: bool,
        /// With --publish, also add the optional SPF and DMARC records.
        #[clap(long, requires = "publish")]
        optional: bool,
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
    },
    #[clap(about = "Delete a mail app.")]
    Delete {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "Send a transactional email from a verified domain.")]
    Send {
        /// Sender address. Must sit on the domain the API key's Mail app has verified.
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
        /// Mail app API key (`smb_mail_…`). Read from SMB_MAIL_API_KEY when omitted.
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
