//! `smb domains`: search for, buy and list domain names. The same calls back the
//! `domains_*` MCP tools.

use crate::{
    cli::CommandResult,
    client,
    cloud_auth::sending::{login_from_environment_or_prompt, NamecheapLogin},
    domains_dns::{
        process_cloudflare, process_dns, process_godaddy, process_namecheap, CloudflareCommands,
        DnsCommands, GodaddyCommands, NamecheapCommands,
    },
    flags::{authorized, done, send},
    session_config,
    token::get_smb_token::get_smb_token,
};
use anyhow::{anyhow, Result};
use clap::Subcommand;
use console::style;
use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use smbcloud_model::domains::{
    DomainQuote, DomainRegistration, DomainSearch, ProjectDomain, RegistrantContact,
    SiteVerificationAdded, SiteVerificationRecord, SiteVerifications,
};
use smbcloud_network::environment::Environment;
use smbcloud_networking::smb_base_url_builder;

/// What a buyer accepts before the first charge.
pub const TERMS_URL: &str = "https://smbcloudmail.com/terms#domains";

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "Check names and prices for a team.")]
    Search {
        #[clap(help = "A name, or a word to try under several extensions.")]
        query: String,
        #[clap(short, long, help = "Team id. Defaults to the selected team.")]
        tenant: Option<i64>,
    },
    #[clap(about = "Hold a price for a name for a few minutes.")]
    Quote {
        name: String,
        #[clap(long, help = "Years to register. Defaults to the registry's minimum.")]
        years: Option<i32>,
        #[clap(short, long, help = "Project to add the domain to.")]
        project: Option<i64>,
        #[clap(short, long)]
        tenant: Option<i64>,
    },
    #[clap(about = "Buy a quoted name. Charges the team's default payment method.")]
    Buy {
        quote_id: String,
        #[clap(long, help = "The quoted price in cents, as `quote` showed it.")]
        accept_price: i64,
        #[clap(long, help = "Accept the domain terms and the registry's rules.")]
        accept_terms: bool,
    },
    #[clap(about = "List a team's domain purchases.")]
    List {
        #[clap(short, long)]
        tenant: Option<i64>,
    },
    #[clap(about = "Show one purchase.")]
    Show { id: String },
    #[clap(about = "Add a name you own elsewhere to a project, ready to be verified.")]
    Add {
        #[clap(help = "The domain name, for example example.com.")]
        name: String,
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
    },
    #[clap(about = "Prove a project's domain is yours, so it can be used.")]
    Verify {
        #[clap(help = "The domain name, as added to the project.")]
        name: String,
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
        #[clap(
            long,
            help = "Publish the proof record through Cloudflare. Reads a token from \
                    CLOUDFLARE_API_TOKEN, or asks for one. The token needs Zone Read and \
                    DNS Edit on that one zone; delete it afterwards."
        )]
        cloudflare: bool,
        #[clap(
            long,
            conflicts_with = "cloudflare",
            help = "Publish the proof record through Namecheap. Reads NAMECHEAP_API_USER and \
                    NAMECHEAP_API_KEY, or asks. Leave it empty to use the login your team saved."
        )]
        namecheap: bool,
    },
    #[clap(about = "List and set DNS records on a project's verified domain.")]
    Dns {
        #[clap(subcommand)]
        command: DnsCommands,
    },
    #[clap(about = "The team's Cloudflare connection, used to write DNS records.")]
    Cloudflare {
        #[clap(subcommand)]
        command: CloudflareCommands,
    },
    #[clap(about = "The team's saved Namecheap login, used to write DNS records.")]
    Namecheap {
        #[clap(subcommand)]
        command: NamecheapCommands,
    },
    #[clap(about = "The team's saved GoDaddy key, used to write DNS records.")]
    Godaddy {
        #[clap(subcommand)]
        command: GodaddyCommands,
    },
    #[clap(about = "The registrant contact names are registered under.")]
    Contact {
        #[clap(subcommand)]
        command: ContactCommands,
    },
    #[clap(
        name = "site-verification",
        about = "Publish the record Google, Bing, Apple or Meta ask for, on a name bought here."
    )]
    SiteVerification {
        #[clap(subcommand)]
        command: SiteVerificationCommands,
    },
}

/// The services that can be asked for a verification record. The API takes the
/// same lowercase keys.
#[derive(
    clap::ValueEnum,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum SiteVerificationService {
    #[clap(help = "Google Search Console: a google-site-verification TXT record.")]
    Google,
    #[clap(help = "Bing Webmaster Tools: a CNAME to verify.bing.com.")]
    Bing,
    #[clap(help = "Apple: an apple-domain-verification TXT record.")]
    Apple,
    #[clap(help = "Meta: a facebook-domain-verification TXT record.")]
    Meta,
    #[clap(help = "Any other TXT record, at the apex or a label of the domain.")]
    Txt,
}

impl SiteVerificationService {
    pub fn key(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Bing => "bing",
            Self::Apple => "apple",
            Self::Meta => "meta",
            Self::Txt => "txt",
        }
    }
}

#[derive(Subcommand)]
pub enum SiteVerificationCommands {
    #[clap(about = "Show the verification records a domain already publishes.")]
    List {
        #[clap(help = "The domain name, as added to the project.")]
        name: String,
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
    },
    #[clap(about = "Publish a verification record. Adds it and never replaces another.")]
    Add {
        #[clap(help = "The domain name, as added to the project.")]
        name: String,
        #[clap(long, value_enum, help = "Who asked for the record.")]
        service: SiteVerificationService,
        #[clap(
            long,
            help = "The value you were given: the whole string or just the token."
        )]
        value: String,
        #[clap(
            long,
            help = "Only for `txt`: `@` for the apex, or a label such as `_acme`."
        )]
        record_name: Option<String>,
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum ContactCommands {
    #[clap(about = "Show a team's contact.")]
    Get {
        #[clap(short, long)]
        tenant: Option<i64>,
    },
    #[clap(about = "Save a team's contact, replacing the whole of it.")]
    Set {
        #[clap(short, long)]
        tenant: Option<i64>,
        #[clap(flatten)]
        fields: Box<ContactFields>,
    },
}

#[derive(clap::Args, Clone, Debug)]
pub struct ContactFields {
    #[clap(long)]
    pub organization_name: Option<String>,
    #[clap(long)]
    pub first_name: String,
    #[clap(long)]
    pub last_name: String,
    #[clap(long)]
    pub address1: String,
    #[clap(long)]
    pub address2: Option<String>,
    #[clap(long)]
    pub city: String,
    #[clap(long)]
    pub state_province: String,
    #[clap(long)]
    pub postal_code: String,
    #[clap(long, help = "Two letters, for example SE.")]
    pub country: String,
    #[clap(long, help = "Like +1.4155551234.")]
    pub phone: String,
    #[clap(long)]
    pub email: String,
    #[clap(long, help = "Swedish organisation or personal number.")]
    pub registrant_number: Option<String>,
}

impl From<ContactFields> for RegistrantContact {
    fn from(fields: ContactFields) -> Self {
        RegistrantContact {
            organization_name: fields.organization_name,
            first_name: fields.first_name,
            last_name: fields.last_name,
            address1: fields.address1,
            address2: fields.address2,
            city: fields.city,
            state_province: fields.state_province,
            postal_code: fields.postal_code,
            country: fields.country,
            phone: fields.phone,
            email: fields.email,
            registrant_number: fields.registrant_number,
        }
    }
}

#[derive(Deserialize)]
struct RegistrationEnvelope {
    registration: DomainRegistration,
}

#[derive(Deserialize)]
struct RegistrationList {
    registrations: Vec<DomainRegistration>,
}

#[derive(Deserialize)]
struct ContactEnvelope {
    contact: Option<RegistrantContact>,
}

pub(crate) fn tenant_id(env: Environment, tenant: Option<i64>) -> Result<i64> {
    if let Some(tenant) = tenant {
        return Ok(tenant);
    }
    session_config::current_tenant_id(env)?
        .and_then(|id| id.trim().parse().ok())
        .ok_or_else(|| anyhow!("Pass --tenant <id>, or select one with `smb tenant use`."))
}

fn registrar_url(env: Environment, path: &str, params: &[(&str, &str)]) -> String {
    let mut builder = smb_base_url_builder(env, client());
    builder.add_route("v1/registrar");
    builder.add_route(path);
    for (name, value) in params {
        builder.add_param(name, value);
    }
    builder.build()
}

pub(crate) async fn search(
    env: Environment,
    token: &str,
    tenant: i64,
    query: &str,
) -> Result<DomainSearch> {
    let tenant = tenant.to_string();
    // The builder does not escape values, so anything but a name is refused.
    let query = searchable(query)?;
    let url = registrar_url(env, "search", &[("q", &query), ("tenant_id", &tenant)]);
    send(authorized(Client::new().get(url), token)).await
}

fn searchable(query: &str) -> Result<String> {
    let query = query.trim().to_ascii_lowercase();
    let ok = !query.is_empty()
        && query
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    ok.then_some(query)
        .ok_or_else(|| anyhow!("Search for letters, digits, hyphens and dots."))
}

pub(crate) async fn quote(
    env: Environment,
    token: &str,
    tenant: i64,
    name: &str,
    years: Option<i32>,
    project: Option<i64>,
) -> Result<DomainQuote> {
    let body = json!({
        "tenant_id": tenant,
        "name": name,
        "years": years,
        "project_id": project,
    });
    let url = registrar_url(env, "quotes", &[]);
    send(authorized(Client::new().post(url), token).json(&body)).await
}

pub(crate) async fn buy(
    env: Environment,
    token: &str,
    quote_id: &str,
    accept_price_cents: i64,
    accept_terms: bool,
) -> Result<DomainRegistration> {
    if !accept_terms {
        return Err(anyhow!(
            "Buying means accepting the domain terms ({TERMS_URL}) and the registry's rules. \
             Accept them to continue."
        ));
    }
    let body = json!({ "quote_id": quote_id, "accept_price_cents": accept_price_cents });
    let url = registrar_url(env, "registrations", &[]);
    let envelope: RegistrationEnvelope =
        send(authorized(Client::new().post(url), token).json(&body)).await?;
    Ok(envelope.registration)
}

pub(crate) async fn list(
    env: Environment,
    token: &str,
    tenant: i64,
) -> Result<Vec<DomainRegistration>> {
    let tenant = tenant.to_string();
    let url = registrar_url(env, "registrations", &[("tenant_id", &tenant)]);
    let list: RegistrationList = send(authorized(Client::new().get(url), token)).await?;
    Ok(list.registrations)
}

fn id_segment(id: &str) -> Result<&str> {
    let ok = !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    ok.then_some(id)
        .ok_or_else(|| anyhow!("That is not a purchase id."))
}

pub(crate) async fn show(env: Environment, token: &str, id: &str) -> Result<DomainRegistration> {
    let url = registrar_url(env, &format!("registrations/{}", id_segment(id)?), &[]);
    let envelope: RegistrationEnvelope = send(authorized(Client::new().get(url), token)).await?;
    Ok(envelope.registration)
}

/// One DNS record to make exist. `name` is relative to the domain (`@`, `www`).
#[derive(Debug, serde::Serialize, Deserialize, schemars::JsonSchema)]
pub struct DnsRecordInput {
    /// A, AAAA, CNAME, MX or TXT.
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub content: String,
    /// Seconds, or 1 for the provider's automatic TTL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttl: Option<u32>,
    /// MX priority.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u16>,
    /// Through the DNS host's proxy. New records are DNS only when omitted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxied: Option<bool>,
}

/// The zone and records of a registered name.
pub(crate) async fn dns_list(env: Environment, token: &str, id: &str) -> Result<serde_json::Value> {
    let url = registrar_url(
        env,
        &format!("registrations/{}/dns_records", id_segment(id)?),
        &[],
    );
    send(authorized(Client::new().get(url), token)).await
}

/// Makes the records exist: creates what is missing, updates what differs and
/// deletes nothing.
pub(crate) async fn dns_set(
    env: Environment,
    token: &str,
    id: &str,
    records: &[DnsRecordInput],
) -> Result<serde_json::Value> {
    let url = registrar_url(
        env,
        &format!("registrations/{}/dns_records", id_segment(id)?),
        &[],
    );
    send(authorized(Client::new().put(url), token).json(&json!({ "records": records }))).await
}

pub(crate) async fn get_contact(
    env: Environment,
    token: &str,
    tenant: i64,
) -> Result<Option<RegistrantContact>> {
    let url = registrar_url(env, &format!("tenants/{tenant}/contact"), &[]);
    let envelope: ContactEnvelope = send(authorized(Client::new().get(url), token)).await?;
    Ok(envelope.contact)
}

pub(crate) async fn set_contact(
    env: Environment,
    token: &str,
    tenant: i64,
    contact: &RegistrantContact,
) -> Result<RegistrantContact> {
    let url = registrar_url(env, &format!("tenants/{tenant}/contact"), &[]);
    let envelope: ContactEnvelope =
        send(authorized(Client::new().put(url), token).json(contact)).await?;
    envelope
        .contact
        .ok_or_else(|| anyhow!("smbCloud did not return the saved contact."))
}

/// Where a Cloudflare token comes from. Never an argument: a value on the
/// command line lands in shell history and in the process list.
pub(crate) const CLOUDFLARE_TOKEN_ENV: &str = "CLOUDFLARE_API_TOKEN";

pub(crate) fn project_domains_url(
    env: Environment,
    project: &str,
    rest: &[&str],
) -> Result<String> {
    let mut builder = smb_base_url_builder(env, client());
    builder.add_route("v1/projects");
    builder.add_route(project);
    builder.add_route("domains");
    for part in rest {
        builder.add_route(part);
    }
    if let Some(tenant_id) = session_config::current_tenant_id(env)? {
        builder.add_param("tenant_id", &tenant_id);
    }
    Ok(builder.build())
}

pub(crate) async fn project_domain(
    env: Environment,
    token: &str,
    project: &str,
    name: &str,
) -> Result<ProjectDomain> {
    let url = project_domains_url(env, project, &[])?;
    let domains: Vec<ProjectDomain> = send(authorized(Client::new().get(url), token)).await?;
    let wanted = name.trim().trim_end_matches('.').to_ascii_lowercase();
    domains
        .into_iter()
        .find(|domain| domain.name == wanted)
        .ok_or_else(|| anyhow!("{wanted} is not one of this project's domains."))
}

/// Check the proof record the project's DNS already publishes.
pub(crate) async fn verify_project_domain(
    env: Environment,
    token: &str,
    project: &str,
    name: &str,
) -> Result<ProjectDomain> {
    let domain = project_domain(env, token, project, name).await?;
    let url = project_domains_url(env, project, &[&domain.id.to_string(), "verify"])?;
    send(authorized(Client::new().post(url), token)).await
}

/// Publish the proof record into the domain's Cloudflare zone with the
/// caller's own token, then verify. smbCloud uses the token once and keeps
/// nothing.
pub(crate) async fn verify_through_cloudflare(
    env: Environment,
    token: &str,
    project: &str,
    name: &str,
    cloudflare_token: &str,
) -> Result<ProjectDomain> {
    let domain = project_domain(env, token, project, name).await?;
    let url = project_domains_url(
        env,
        project,
        &[&domain.id.to_string(), "cloudflare", "token"],
    )?;
    let body = json!({ "api_token": cloudflare_token });
    send(authorized(Client::new().post(url), token).json(&body)).await
}

pub(crate) async fn add_project_domain(
    env: Environment,
    token: &str,
    project: &str,
    name: &str,
) -> Result<ProjectDomain> {
    let url = project_domains_url(env, project, &[])?;
    let body = json!({ "domain": { "name": name.trim() } });
    send(authorized(Client::new().post(url), token).json(&body)).await
}

/// Publish the proof record into the domain's Namecheap zone, then verify.
pub(crate) async fn verify_through_namecheap(
    env: Environment,
    token: &str,
    project: &str,
    name: &str,
    login: Option<&NamecheapLogin>,
) -> Result<ProjectDomain> {
    let domain = project_domain(env, token, project, name).await?;
    let url = project_domains_url(env, project, &[&domain.id.to_string(), "namecheap"])?;
    let request = authorized(Client::new().post(url), token);
    let request = match login {
        Some(login) => request.json(login),
        None => request,
    };
    verified_or_pending(send(request).await?)
}

/// The API answers 202 with a message while the record is saved but not yet
/// answering.
fn verified_or_pending(body: serde_json::Value) -> Result<ProjectDomain> {
    if body.get("status").and_then(|status| status.as_str()) == Some("pending") {
        let message = body
            .get("message")
            .and_then(|message| message.as_str())
            .unwrap_or("The record is saved but not answering yet. Verify again in a few minutes.");
        return Err(anyhow!(message.to_string()));
    }
    serde_json::from_value(body)
        .map_err(|error| anyhow!("Unexpected answer from smbCloud: {error}"))
}

/// The verification records a domain publishes, and whether smbCloud holds its zone.
pub(crate) async fn site_verifications(
    env: Environment,
    token: &str,
    project: &str,
    name: &str,
) -> Result<SiteVerifications> {
    let domain = project_domain(env, token, project, name).await?;
    let url = project_domains_url(
        env,
        project,
        &[&domain.id.to_string(), "site_verifications"],
    )?;
    send(authorized(Client::new().get(url), token)).await
}

/// The body the API reads. `name` only counts for the generic `txt` service.
fn site_verification_body(
    service: SiteVerificationService,
    value: &str,
    record_name: Option<&str>,
) -> serde_json::Value {
    let mut body = json!({ "provider": service.key(), "value": value });
    if let (SiteVerificationService::Txt, Some(record_name)) = (service, record_name) {
        body["name"] = json!(record_name);
    }
    body
}

/// Adds the record. Nothing already in the zone is changed or removed.
pub(crate) async fn add_site_verification(
    env: Environment,
    token: &str,
    project: &str,
    name: &str,
    service: SiteVerificationService,
    value: &str,
    record_name: Option<&str>,
) -> Result<SiteVerificationAdded> {
    let domain = project_domain(env, token, project, name).await?;
    let url = project_domains_url(
        env,
        project,
        &[&domain.id.to_string(), "site_verifications"],
    )?;
    let body = site_verification_body(service, value, record_name);
    send(authorized(Client::new().post(url), token).json(&body)).await
}

fn print_site_verification(record: &SiteVerificationRecord) {
    let status = if record.status == "present" {
        style("Live").green()
    } else {
        style("Propagating").yellow()
    };
    println!(
        "{} {} {} [{status}]",
        record.kind,
        style(&record.name).bold(),
        record.value
    );
}

fn cloudflare_token_from(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// The environment variable first, then a hidden prompt on a terminal.
fn read_cloudflare_token() -> Result<String> {
    if let Some(token) = cloudflare_token_from(std::env::var(CLOUDFLARE_TOKEN_ENV).ok()) {
        return Ok(token);
    }
    if !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        return Err(anyhow!(
            "Set {CLOUDFLARE_TOKEN_ENV} to a Cloudflare API token with Zone Read and DNS Edit \
             on this zone."
        ));
    }
    let token = dialoguer::Password::new()
        .with_prompt("Cloudflare API token (Zone Read + DNS Edit, one zone)")
        .interact()?;
    cloudflare_token_from(Some(token)).ok_or_else(|| anyhow!("No token entered."))
}

pub(crate) fn money(cents: i64, currency: &str) -> String {
    format!(
        "{}.{:02} {}",
        cents / 100,
        cents % 100,
        currency.to_ascii_uppercase()
    )
}

fn print_registration(registration: &DomainRegistration) {
    println!(
        "{} {:?} {} {} ({})",
        style(&registration.name).bold(),
        registration.state,
        money(registration.price_cents, &registration.currency),
        registration.expires_at.as_deref().unwrap_or("-"),
        registration.id
    );
}

fn print_contact(contact: &RegistrantContact) {
    if let Some(organization) = &contact.organization_name {
        println!("{organization}");
    }
    println!("{} {}", contact.first_name, contact.last_name);
    println!("{}", contact.address1);
    println!(
        "{} {}, {}",
        contact.postal_code, contact.city, contact.country
    );
    println!("{} {}", contact.email, contact.phone);
}

pub async fn process_domains(env: Environment, commands: Commands) -> Result<CommandResult> {
    let token = get_smb_token(env)?;
    match commands {
        Commands::Search { query, tenant } => {
            let found = search(env, &token, tenant_id(env, tenant)?, &query).await?;
            for result in &found.results {
                let price = match (result.price_cents, &result.currency) {
                    (Some(cents), Some(currency)) if result.available => money(cents, currency),
                    _ => "not available".to_string(),
                };
                println!("{} {price}", style(&result.name).bold());
            }
            if !found.registration_enabled {
                println!("This team cannot buy right now.");
            }
            Ok(done("Done."))
        }
        Commands::Quote {
            name,
            years,
            project,
            tenant,
        } => {
            let quote = quote(env, &token, tenant_id(env, tenant)?, &name, years, project).await?;
            println!(
                "{} for {} year(s): {} (held until {})",
                style(&quote.name).bold(),
                quote.years,
                money(quote.price_cents, &quote.currency),
                quote.quote_expires_at
            );
            println!(
                "Buy it with: smb domains buy {} --accept-price {} --accept-terms",
                quote.id, quote.price_cents
            );
            println!("Terms: {TERMS_URL}");
            Ok(done("Done."))
        }
        Commands::Buy {
            quote_id,
            accept_price,
            accept_terms,
        } => {
            let registration = buy(env, &token, &quote_id, accept_price, accept_terms).await?;
            print_registration(&registration);
            Ok(done("Order placed."))
        }
        Commands::List { tenant } => {
            let registrations = list(env, &token, tenant_id(env, tenant)?).await?;
            for registration in &registrations {
                print_registration(registration);
            }
            Ok(done(if registrations.is_empty() {
                "No domains yet."
            } else {
                "Done."
            }))
        }
        Commands::Show { id } => {
            print_registration(&show(env, &token, &id).await?);
            Ok(done("Done."))
        }
        Commands::Add { name, project } => {
            let project = crate::flags::project_id(env, project)?;
            let domain = add_project_domain(env, &token, &project, &name).await?;
            println!("Added {}.", style(&domain.name).bold());
            if domain.is_verified() {
                return Ok(done("Done."));
            }
            if let Some(challenge) = &domain.challenge {
                println!("Publish this record, then run `smb domains verify`:");
                for field in ["type", "name", "value"] {
                    if let Some(value) = challenge.get(field).and_then(|value| value.as_str()) {
                        println!("  {field}: {value}");
                    }
                }
            }
            Ok(done("Done."))
        }
        Commands::Verify {
            name,
            project,
            cloudflare,
            namecheap,
        } => {
            let project = crate::flags::project_id(env, project)?;
            let domain = if cloudflare {
                let cloudflare_token = read_cloudflare_token()?;
                verify_through_cloudflare(env, &token, &project, &name, &cloudflare_token).await?
            } else if namecheap {
                let login = login_from_environment_or_prompt()?;
                verify_through_namecheap(env, &token, &project, &name, login.as_ref()).await?
            } else {
                verify_project_domain(env, &token, &project, &name).await?
            };
            println!("{} is verified.", style(&domain.name).bold());
            Ok(done("Done."))
        }
        Commands::SiteVerification { command } => match command {
            SiteVerificationCommands::List { name, project } => {
                let project = crate::flags::project_id(env, project)?;
                let found = site_verifications(env, &token, &project, &name).await?;
                if !found.registered {
                    return Ok(done(
                        "This domain was not bought through smbCloud Domains. Add the record at \
                         your DNS host.",
                    ));
                }
                for record in &found.records {
                    print_site_verification(record);
                }
                Ok(done(if found.records.is_empty() {
                    "No verification records yet."
                } else {
                    "Done."
                }))
            }
            SiteVerificationCommands::Add {
                name,
                service,
                value,
                record_name,
                project,
            } => {
                let project = crate::flags::project_id(env, project)?;
                let added = add_site_verification(
                    env,
                    &token,
                    &project,
                    &name,
                    service,
                    &value,
                    record_name.as_deref(),
                )
                .await?;
                print_site_verification(&added.record);
                Ok(done(if added.status == "present" {
                    "Published and answering. You can verify now."
                } else {
                    "Published. It is not answering yet, so wait a minute before you verify."
                }))
            }
        },
        Commands::Dns { command } => process_dns(env, &token, command).await,
        Commands::Cloudflare { command } => process_cloudflare(env, &token, command).await,
        Commands::Namecheap { command } => process_namecheap(env, &token, command).await,
        Commands::Godaddy { command } => process_godaddy(env, &token, command).await,
        Commands::Contact { command } => match command {
            ContactCommands::Get { tenant } => {
                match get_contact(env, &token, tenant_id(env, tenant)?).await? {
                    Some(contact) => {
                        print_contact(&contact);
                        Ok(done("Done."))
                    }
                    None => Ok(done("No contact saved yet.")),
                }
            }
            ContactCommands::Set { tenant, fields } => {
                let saved =
                    set_contact(env, &token, tenant_id(env, tenant)?, &(*fields).into()).await?;
                print_contact(&saved);
                Ok(done("Contact saved."))
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_keeps_two_decimals() {
        assert_eq!(money(2974, "eur"), "29.74 EUR");
        assert_eq!(money(11200, "usd"), "112.00 USD");
        assert_eq!(money(5, "eur"), "0.05 EUR");
    }

    #[test]
    fn a_query_cannot_add_parameters() {
        assert_eq!(searchable(" Example.SE ").unwrap(), "example.se");
        assert!(searchable("a&tenant_id=1").is_err());
        assert!(searchable("").is_err());
    }

    #[test]
    fn a_dns_record_serialises_the_way_the_api_reads_it() {
        let record = DnsRecordInput {
            kind: "A".into(),
            name: "@".into(),
            content: "203.0.113.7".into(),
            ttl: None,
            priority: None,
            proxied: None,
        };
        assert_eq!(
            serde_json::to_value(&record).unwrap(),
            json!({"type": "A", "name": "@", "content": "203.0.113.7"})
        );
    }

    #[test]
    fn a_pending_answer_is_reported_with_its_message() {
        let pending = serde_json::json!({ "status": "pending", "message": "Not answering yet." });
        assert!(matches!(
            verified_or_pending(pending),
            Err(error) if error.to_string() == "Not answering yet."
        ));
    }

    #[test]
    fn a_blank_cloudflare_token_is_no_token() {
        assert_eq!(cloudflare_token_from(None), None);
        assert_eq!(cloudflare_token_from(Some("  \n".into())), None);
        assert_eq!(
            cloudflare_token_from(Some(" abc\n".into())),
            Some("abc".into())
        );
    }

    #[test]
    fn a_purchase_id_cannot_leave_its_path() {
        assert!(id_segment("e475dff8-a603-4abc-8201-5a6894100013").is_ok());
        assert!(id_segment("../contact").is_err());
    }
    #[test]
    fn only_txt_sends_a_record_name() {
        assert_eq!(
            site_verification_body(
                SiteVerificationService::Google,
                "google-site-verification=a",
                Some("x")
            ),
            json!({"provider": "google", "value": "google-site-verification=a"})
        );
        assert_eq!(
            site_verification_body(SiteVerificationService::Txt, "v", Some("_acme")),
            json!({"provider": "txt", "value": "v", "name": "_acme"})
        );
        assert_eq!(
            site_verification_body(SiteVerificationService::Txt, "v", None),
            json!({"provider": "txt", "value": "v"})
        );
    }

    #[test]
    fn service_keys_match_the_api() {
        for (service, key) in [
            (SiteVerificationService::Google, "google"),
            (SiteVerificationService::Bing, "bing"),
            (SiteVerificationService::Apple, "apple"),
            (SiteVerificationService::Meta, "meta"),
            (SiteVerificationService::Txt, "txt"),
        ] {
            assert_eq!(service.key(), key);
            assert_eq!(serde_json::to_value(service).unwrap(), json!(key));
        }
    }
}
