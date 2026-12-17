use clap::Subcommand;
use smbcloud_model::deploy_plan::DEPLOY_PAID_PLANS;

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "List your tenants.")]
    List {},
    #[clap(about = "Show a tenant.")]
    Show {
        #[clap(short, long, required = true)]
        id: String,
    },
    #[clap(about = "Create an organization tenant.")]
    New {
        #[clap(short, long, required = true)]
        name: String,
    },
    #[clap(about = "Rename a tenant.")]
    Update {
        #[clap(short, long, required = true)]
        id: String,
        #[clap(short, long, required = true)]
        name: String,
    },
    #[clap(about = "Delete an organization tenant.")]
    Delete {
        #[clap(short, long, required = true)]
        id: String,
    },
    #[clap(about = "List a tenant's saved payment methods. Add one in the web console.")]
    PaymentMethods {
        /// The tenant ID.
        #[clap(short, long, required = true)]
        id: String,
    },
    #[clap(about = "Make a saved payment method the tenant's default.")]
    PaymentMethodDefault {
        /// The tenant ID.
        #[clap(short, long, required = true)]
        id: String,
        /// The payment method ID, from `payment-methods`.
        #[clap(short, long, required = true)]
        method: String,
    },
    #[clap(about = "Remove a saved payment method from a tenant.")]
    PaymentMethodRemove {
        /// The tenant ID.
        #[clap(short, long, required = true)]
        id: String,
        /// The payment method ID, from `payment-methods`.
        #[clap(short, long, required = true)]
        method: String,
    },
    #[clap(about = "Show a tenant's Deploy plan and how many apps it uses.")]
    DeployPlan {
        /// The tenant ID.
        #[clap(short, long, required = true)]
        id: String,
    },
    #[clap(about = "Start a Deploy checkout for a tenant and print the page to open.")]
    DeployUpgrade {
        /// The tenant ID.
        #[clap(short, long, required = true)]
        id: String,
        /// The plan to buy.
        #[clap(short, long, required = true, value_parser = DEPLOY_PAID_PLANS)]
        plan: String,
    },
    #[clap(about = "Print a link to a tenant's billing portal: plans, invoices, cancellation.")]
    Billing {
        /// The tenant ID.
        #[clap(short, long, required = true)]
        id: String,
    },
    #[clap(about = "Select a tenant for the current CLI session.")]
    Use {
        #[clap(short, long, required = true)]
        id: String,
    },
}
