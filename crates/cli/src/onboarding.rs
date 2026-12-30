//! `smb onboarding`: a few questions about the signed-in person, and what to do
//! next. The same calls back the `onboarding_*` MCP tools.

use crate::{
    cli::CommandResult,
    client,
    flags::{authorized, done, send},
    token::get_smb_token::get_smb_token,
};
use anyhow::{anyhow, Result};
use clap::{Subcommand, ValueEnum};
use console::style;
use reqwest::Client;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use smbcloud_model::onboarding::{
    CurrentProvider, FirstProduct, Onboarding, OnboardingInput, Purpose, TeamSize,
};
use smbcloud_network::environment::Environment;
use smbcloud_networking::smb_base_url_builder;

/// The answers as words, the way they are typed and the way an agent reads them.
macro_rules! choice {
    ($name:ident => $model:ident { $($variant:ident = $word:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize, JsonSchema)]
        pub enum $name {
            $(
                #[value(name = $word)]
                #[serde(rename = $word)]
                $variant,
            )+
        }

        impl From<$name> for $model {
            fn from(choice: $name) -> Self {
                match choice {
                    $($name::$variant => $model::$variant,)+
                }
            }
        }

        impl From<$model> for $name {
            fn from(value: $model) -> Self {
                match value {
                    $($model::$variant => $name::$variant,)+
                }
            }
        }
    };
}

choice!(PurposeChoice => Purpose {
    Personal = "personal", Business = "business", Project = "project",
    Signups = "signups", Looking = "looking",
});
choice!(TeamSizeChoice => TeamSize {
    Solo = "solo", UpTo10 = "up_to_10", UpTo50 = "up_to_50", Over50 = "over_50",
});
choice!(ProviderChoice => CurrentProvider {
    GoogleWorkspace = "google_workspace", Microsoft365 = "microsoft_365",
    FreeMail = "free_mail", Other = "other", None = "none",
});
choice!(FirstProductChoice => FirstProduct {
    Deploy = "deploy", Auth = "auth", Email = "email", Domain = "domain",
    Database = "database", Unsure = "unsure",
});

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "Show your answers, the open questions and what to do next.")]
    Show {},
    #[clap(about = "Save answers about yourself. Only the options you pass are changed.")]
    Update {
        #[clap(long, help = "Your name.")]
        name: Option<String>,
        #[clap(long, help = "What you use smbCloud for.")]
        purpose: Option<PurposeChoice>,
        #[clap(long, help = "Company or project, for a business or project.")]
        company: Option<String>,
        #[clap(long)]
        website: Option<String>,
        #[clap(long)]
        team_size: Option<TeamSizeChoice>,
        #[clap(long, help = "The email service you use today.")]
        current_provider: Option<ProviderChoice>,
        #[clap(long, help = "What you are building.")]
        building: Option<String>,
        #[clap(long, help = "What you want to do first.")]
        first_product: Option<FirstProductChoice>,
    },
    #[clap(about = "Skip the questions.")]
    Skip {},
}

pub async fn process_onboarding(env: Environment, commands: Commands) -> Result<CommandResult> {
    let token = get_smb_token(env)?;
    let onboarding = match commands {
        Commands::Show {} => show(env, &token).await?,
        Commands::Skip {} => {
            let input = OnboardingInput {
                skipped: Some(true),
                ..Default::default()
            };
            update(env, &token, &input).await?;
            return Ok(done(
                "Skipped. `smb onboarding update` still works any time.",
            ));
        }
        Commands::Update {
            name,
            purpose,
            company,
            website,
            team_size,
            current_provider,
            building,
            first_product,
        } => {
            let input = OnboardingInput {
                full_name: name,
                purpose: purpose.map(Into::into),
                company_name: company,
                website,
                team_size: team_size.map(Into::into),
                current_provider: current_provider.map(Into::into),
                building,
                first_product: first_product.map(Into::into),
                ..Default::default()
            };
            if input == OnboardingInput::default() {
                return Err(anyhow!(
                    "Nothing to save. See `smb onboarding update --help`."
                ));
            }
            update(env, &token, &input).await?
        }
    };
    print_onboarding(&onboarding);
    Ok(done("Done."))
}

pub(crate) async fn show(env: Environment, token: &str) -> Result<Onboarding> {
    send(authorized(Client::new().get(welcome_url(env)), token)).await
}

pub(crate) async fn update(
    env: Environment,
    token: &str,
    input: &OnboardingInput,
) -> Result<Onboarding> {
    send(authorized(Client::new().patch(welcome_url(env)), token).json(input)).await
}

/// Where a person sets what only they can set.
pub(crate) const ACCOUNT_URL: &str = "https://console.smbcloud.xyz/account/general";

/// What an agent is shown: the answers as words, and whether a phone number was
/// given instead of the number.
pub(crate) fn for_agent(onboarding: &Onboarding) -> Result<serde_json::Value> {
    let mut value = serde_json::to_value(onboarding)?;
    let Some(fields) = value.as_object_mut() else {
        return Err(anyhow!("Unexpected answer from smbCloud."));
    };
    let words = [
        (
            "purpose",
            serde_json::to_value(onboarding.purpose.map(PurposeChoice::from))?,
        ),
        (
            "team_size",
            serde_json::to_value(onboarding.team_size.map(TeamSizeChoice::from))?,
        ),
        (
            "current_provider",
            serde_json::to_value(onboarding.current_provider.map(ProviderChoice::from))?,
        ),
        (
            "first_product",
            serde_json::to_value(onboarding.first_product.map(FirstProductChoice::from))?,
        ),
        (
            "call_phone_given",
            serde_json::Value::Bool(onboarding.call_phone.is_some()),
        ),
        ("account_url", ACCOUNT_URL.into()),
    ];
    for (key, word) in words {
        fields.insert(key.to_owned(), word);
    }
    Ok(value)
}

fn welcome_url(env: Environment) -> String {
    let mut builder = smb_base_url_builder(env, client());
    builder.add_route("v1/account/welcome");
    builder.build()
}

fn print_onboarding(onboarding: &Onboarding) {
    let word = |value: Option<String>| value.unwrap_or_else(|| "-".to_owned());
    let name_of = |choice: Option<serde_json::Value>| {
        word(choice.and_then(|value| value.as_str().map(str::to_owned)))
    };
    let answers = [
        ("Name", word(onboarding.full_name.clone())),
        (
            "Using it for",
            name_of(serde_json::to_value(onboarding.purpose.map(PurposeChoice::from)).ok()),
        ),
        ("Company", word(onboarding.company_name.clone())),
        ("Website", word(onboarding.website.clone())),
        (
            "Team size",
            name_of(serde_json::to_value(onboarding.team_size.map(TeamSizeChoice::from)).ok()),
        ),
        ("Building", word(onboarding.building.clone())),
        (
            "First",
            name_of(
                serde_json::to_value(onboarding.first_product.map(FirstProductChoice::from)).ok(),
            ),
        ),
    ];
    for (label, answer) in answers {
        println!("{:<14}{answer}", style(label).dim());
    }

    if !onboarding.steps.is_empty() {
        println!("\n{}", style("Next").bold());
    }
    for step in &onboarding.steps {
        let mark = if step.done { "✔" } else { "○" };
        let how = step
            .command
            .as_deref()
            .filter(|_| !step.done)
            .unwrap_or(&step.url);
        println!("{mark} {}  {}", step.title, style(how).dim());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_typed_as_the_api_names_them() {
        let typed = TeamSizeChoice::from_str("up_to_10", false);
        assert_eq!(typed, Ok(TeamSizeChoice::UpTo10));
        assert_eq!(TeamSize::from(TeamSizeChoice::UpTo10), TeamSize::UpTo10);
    }

    #[test]
    fn an_agent_reads_words_and_never_the_phone_number() {
        let onboarding: Onboarding = serde_json::from_value(serde_json::json!({
            "full_name": null, "purpose": 2, "company_name": null, "website": null,
            "current_provider": null, "team_size": null, "building": null,
            "first_product": 3, "call_phone": "+46 70 000 00 00", "skipped": false,
            "prompt": false, "getting_started_hidden": false
        }))
        .unwrap();

        let shown = for_agent(&onboarding).unwrap();

        assert_eq!(shown["purpose"], "project");
        assert_eq!(shown["first_product"], "domain");
        assert_eq!(shown["call_phone_given"], true);
        assert!(!shown.to_string().contains("+46"));
    }
}
