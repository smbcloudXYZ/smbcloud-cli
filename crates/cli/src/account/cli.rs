use clap::Subcommand;

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "Create an account with your email address.")]
    Signup {},
    #[clap(about = "Log in to your account. If you need one first, run `smb signup`.")]
    Login {},
    #[clap(about = "Log out of the active account, or of the one named with --user.")]
    Logout {
        /// Email of the account to log out of. Defaults to the active one.
        #[arg(short, long)]
        user: Option<String>,
    },
    #[clap(about = "Switch the active account. With two accounts it toggles.")]
    Switch {
        /// Email of the account to switch to.
        email: Option<String>,
    },
    #[clap(
        about = "List the accounts you are logged in to.",
        visible_alias = "status"
    )]
    List {},
    #[clap(about = "List which account `smb deploy` remembers for each project.")]
    Projects {
        /// Forget the account remembered for this project id.
        #[arg(long, value_name = "PROJECT_ID")]
        forget: Option<i32>,
    },
    #[clap(about = "Start the password reset flow.")]
    Forgot {},
}
