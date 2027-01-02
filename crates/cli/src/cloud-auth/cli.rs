use clap::{Subcommand, ValueEnum};

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "List your Auth apps.")]
    List {
        #[clap(long)]
        project_id: Option<String>,
    },
    #[clap(about = "Show an Auth app.")]
    Show {
        #[clap(long, required = true)]
        id: String,
        #[clap(long, help = "Also print the app secret.")]
        show_secret: bool,
    },
    #[clap(about = "Create an Auth app.")]
    New {
        #[clap(long, required = true)]
        name: String,
        #[clap(long)]
        project_id: Option<String>,
        #[clap(long)]
        support_email: Option<String>,
    },
    #[clap(about = "Update an Auth app.")]
    Update {
        #[clap(long, required = true)]
        id: String,
        #[clap(long)]
        name: Option<String>,
        #[clap(long)]
        support_email: Option<String>,
    },
    #[clap(about = "Delete an Auth app.")]
    Delete {
        #[clap(long, required = true)]
        id: String,
    },
    #[clap(about = "How an Auth app's sign-in pages and emails look.")]
    Branding {
        #[clap(subcommand)]
        command: BrandingCommands,
    },
    #[clap(about = "The OAuth clients of an Auth app.")]
    Clients {
        #[clap(subcommand)]
        command: ClientsCommands,
    },
    #[clap(about = "Set up the domain an Auth app sends mail from: its support email's.")]
    Sending {
        #[clap(subcommand)]
        command: SendingCommands,
    },
}

#[derive(Subcommand)]
pub enum BrandingCommands {
    #[clap(about = "Show the name, logo and accent colour.")]
    Show {
        #[clap(long, help = "Auth app id.")]
        id: String,
    },
    #[clap(about = "Change the name, logo or accent colour. Only what you pass changes.")]
    Set {
        #[clap(long, help = "Auth app id.")]
        id: String,
        #[clap(
            long = "client",
            help = "Change one OAuth client (auc_…) instead of the Auth app."
        )]
        client_id: Option<String>,
        #[clap(long, help = "Name shown on the sign-in pages.")]
        name: Option<String>,
        #[clap(long, help = "An https:// image URL.")]
        logo_url: Option<String>,
        #[clap(long, help = "#rgb or #rrggbb.")]
        accent_color: Option<String>,
        #[clap(long, value_enum, help = "Go back to the default. Repeatable.")]
        clear: Vec<BrandingField>,
    },
}

#[derive(Subcommand)]
pub enum ClientsCommands {
    #[clap(about = "List the OAuth clients and their redirect URIs.")]
    List {
        #[clap(long, help = "Auth app id.")]
        id: String,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum BrandingField {
    Name,
    LogoUrl,
    AccentColor,
}

#[derive(Subcommand)]
pub enum SendingCommands {
    #[clap(about = "Show the DNS records, and whether the domain is verified and allowed.")]
    Status {
        #[clap(long, help = "Auth app id.")]
        id: String,
    },
    #[clap(about = "Register the domain and get the DNS records to publish.")]
    Setup {
        #[clap(long, help = "Auth app id.")]
        id: String,
    },
    #[clap(
        about = "Write the DNS records at your DNS host. MX and SPF are left alone.",
        long_about = "Write the DNS records at your DNS host. MX and SPF are left alone.\n\n\
                      With --namecheap, the login is read from NAMECHEAP_API_USER and \
                      NAMECHEAP_API_KEY, or asked for. Leave it empty to use the login your \
                      team saved."
    )]
    Publish {
        #[clap(long, help = "Auth app id.")]
        id: String,
        #[clap(long, required = true, help = "The domain is hosted at Namecheap.")]
        namecheap: bool,
    },
    #[clap(about = "Let the Auth app send from the domain, once it is verified.")]
    Enable {
        #[clap(long, help = "Auth app id.")]
        id: String,
    },
    #[clap(about = "Stop the Auth app sending from the domain.")]
    Disable {
        #[clap(long, help = "Auth app id.")]
        id: String,
    },
}
