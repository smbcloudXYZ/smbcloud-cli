//! DNS records of a project's verified domain, and the team's Cloudflare,
//! Namecheap and GoDaddy connections. The same calls back the MCP tools.

use crate::{
    ci,
    cli::CommandResult,
    client,
    domains::{project_domain, project_domains_url, tenant_id, DnsRecordInput},
    flags::{authorized, done, project_id, send},
};
use anyhow::{anyhow, Result};
use clap::{Args, Subcommand};
use console::style;
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use smbcloud_model::domains::{
    CloudflareConnectionState, DnsLoginList, DnsRecordList, DnsRecordResult, DnsRecordValue,
    GodaddyConnectionState, NamecheapConnectionState,
};
use smbcloud_network::environment::Environment;
use smbcloud_networking::smb_base_url_builder;
use std::{io::IsTerminal, path::PathBuf};

/// Where a team connects a DNS host: Cloudflare's sign-in needs a browser, and
/// an API key is not something to type on a command line.
const INTEGRATIONS_URL: &str = "https://console.smbcloud.xyz/settings/integrations";

#[derive(Subcommand)]
pub enum DnsCommands {
    #[clap(about = "List the records of a project's verified domain.")]
    List {
        #[clap(help = "The domain name, as added to the project.")]
        domain: String,
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
    },
    #[clap(
        about = "Create missing records and update differing ones. Nothing is deleted.",
        after_help = "Examples:\n  smb domains dns set example.com --type A --content 192.0.2.1\n  \
                      smb domains dns set example.com --file records.json --dry-run"
    )]
    Set(SetArgs),
}

#[derive(Args)]
pub struct SetArgs {
    #[clap(help = "The domain name, as added to the project.")]
    domain: String,
    #[clap(short, long, help = "Project id. Defaults to the selected project.")]
    project: Option<String>,
    #[clap(
        long = "type",
        requires = "content",
        required_unless_present = "file",
        help = "A, AAAA, CNAME, MX or TXT."
    )]
    kind: Option<String>,
    #[clap(
        long,
        default_value = "@",
        help = "Record name, relative to the domain."
    )]
    name: String,
    #[clap(long, requires = "kind", help = "The record's value.")]
    content: Option<String>,
    #[clap(long, help = "MX priority.")]
    priority: Option<u16>,
    #[clap(long, help = "Seconds, or 1 for automatic.")]
    ttl: Option<u32>,
    #[clap(
        long,
        help = "Send traffic through Cloudflare's proxy. New records are DNS only."
    )]
    proxied: Option<bool>,
    #[clap(
        long,
        conflicts_with_all = ["kind", "name", "content", "priority", "ttl", "proxied"],
        help = "A JSON array of records: type, name, content, and optionally priority, ttl, proxied."
    )]
    file: Option<PathBuf>,
    #[clap(long, help = "Show what would change and write nothing.")]
    dry_run: bool,
    #[clap(long, help = "Do not ask before writing.")]
    yes: bool,
}

impl SetArgs {
    fn records(&self) -> Result<Vec<DnsRecordInput>> {
        if let Some(file) = &self.file {
            let text = std::fs::read_to_string(file)
                .map_err(|error| anyhow!("Could not read {}: {error}", file.display()))?;
            return serde_json::from_str(&text)
                .map_err(|error| anyhow!("{} is not a list of records: {error}", file.display()));
        }
        let (Some(kind), Some(content)) = (&self.kind, &self.content) else {
            return Err(anyhow!("Pass --type and --content, or --file."));
        };
        Ok(vec![DnsRecordInput {
            kind: kind.to_ascii_uppercase(),
            name: self.name.clone(),
            content: content.clone(),
            ttl: self.ttl,
            priority: self.priority,
            proxied: self.proxied,
        }])
    }
}

#[derive(Subcommand)]
pub enum CloudflareCommands {
    #[clap(about = "Open the console page that connects a team to Cloudflare.")]
    Connect,
    #[clap(about = "Show whether a team is connected to Cloudflare.")]
    Status {
        #[clap(short, long, help = "Team id. Defaults to the selected team.")]
        tenant: Option<i64>,
    },
    #[clap(about = "Revoke a team's Cloudflare sign-in and forget it.")]
    Disconnect {
        #[clap(short, long, help = "Team id. Defaults to the selected team.")]
        tenant: Option<i64>,
        #[clap(long, help = "Confirm.")]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum NamecheapCommands {
    #[clap(about = "Open the console page that saves a team's Namecheap API login.")]
    Connect,
    #[clap(about = "Show whether a team saved a Namecheap login.")]
    Status {
        #[clap(short, long, help = "Team id. Defaults to the selected team.")]
        tenant: Option<i64>,
    },
    #[clap(about = "Forget a team's saved Namecheap login.")]
    Disconnect {
        #[clap(short, long, help = "Team id. Defaults to the selected team.")]
        tenant: Option<i64>,
        #[clap(long, help = "Confirm.")]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum GodaddyCommands {
    #[clap(about = "Open the console page that saves a team's GoDaddy API key.")]
    Connect,
    #[clap(about = "Show whether a team saved a GoDaddy key.")]
    Status {
        #[clap(short, long, help = "Team id. Defaults to the selected team.")]
        tenant: Option<i64>,
    },
    #[clap(about = "Forget a team's saved GoDaddy key.")]
    Disconnect {
        #[clap(short, long, help = "Team id. Defaults to the selected team.")]
        tenant: Option<i64>,
        #[clap(long, help = "Confirm.")]
        yes: bool,
    },
}

async fn records_url(env: Environment, token: &str, project: &str, name: &str) -> Result<String> {
    let domain = project_domain(env, token, project, name).await?;
    project_domains_url(env, project, &[&domain.id.to_string(), "dns_records"])
}

pub(crate) async fn list_records(
    env: Environment,
    token: &str,
    project: &str,
    domain: &str,
) -> Result<DnsRecordList> {
    let url = records_url(env, token, project, domain).await?;
    send(authorized(Client::new().get(url), token)).await
}

pub(crate) async fn set_records(
    env: Environment,
    token: &str,
    project: &str,
    domain: &str,
    records: &[DnsRecordInput],
    dry_run: bool,
) -> Result<DnsRecordResult> {
    let url = records_url(env, token, project, domain).await?;
    let body = json!({ "records": records, "dry_run": dry_run });
    send(authorized(Client::new().put(url), token).json(&body)).await
}

fn connection_url(env: Environment, tenant: i64) -> String {
    let mut builder = smb_base_url_builder(env, client());
    builder.add_route("v1/tenants");
    builder.add_route(&tenant.to_string());
    builder.add_route("cloudflare_connection");
    builder.build()
}

pub(crate) async fn connection(
    env: Environment,
    token: &str,
    tenant: i64,
) -> Result<CloudflareConnectionState> {
    send(authorized(
        Client::new().get(connection_url(env, tenant)),
        token,
    ))
    .await
}

async fn disconnect(url: String, token: &str) -> Result<()> {
    let response = authorized(Client::new().delete(url), token)
        .send()
        .await
        .map_err(|error| anyhow!("Couldn't reach smbCloud: {error}"))?;
    let status = response.status();
    if status == StatusCode::NO_CONTENT {
        return Ok(());
    }
    let body = response.text().await?;
    Err(anyhow!(crate::flags::error_message(status.as_u16(), &body)))
}

fn logins_url(env: Environment, tenant: i64, provider: Option<&str>) -> String {
    let mut builder = smb_base_url_builder(env, client());
    builder.add_route("v1/tenants");
    builder.add_route(&tenant.to_string());
    builder.add_route("dns_credentials");
    if let Some(provider) = provider {
        builder.add_route(provider);
    }
    builder.build()
}

pub(crate) async fn namecheap_connection(
    env: Environment,
    token: &str,
    tenant: i64,
) -> Result<NamecheapConnectionState> {
    let url = logins_url(env, tenant, None);
    let list: DnsLoginList = send(authorized(Client::new().get(url), token)).await?;
    Ok(list.into())
}

pub(crate) async fn godaddy_connection(
    env: Environment,
    token: &str,
    tenant: i64,
) -> Result<GodaddyConnectionState> {
    let url = logins_url(env, tenant, None);
    let list: DnsLoginList = send(authorized(Client::new().get(url), token)).await?;
    Ok(list.into())
}

/// Writes the record an app's custom domain needs, DNS only, with the team's
/// saved sign-in.
pub(crate) async fn publish_app_domain_dns(
    env: Environment,
    token: &str,
    app_id: &str,
    domain_id: i64,
) -> Result<Value> {
    if !app_id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(anyhow!("That is not an app id."));
    }
    let mut builder = smb_base_url_builder(env, client());
    builder.add_route("v1/apps");
    builder.add_route(app_id);
    builder.add_route("domains");
    builder.add_route(&domain_id.to_string());
    builder.add_route("dns");
    send(authorized(Client::new().post(builder.build()), token).json(&json!({}))).await
}

fn show_value(value: &DnsRecordValue) -> String {
    let mut shown = match value.priority {
        Some(priority) => format!("{priority} {}", value.content),
        None => value.content.clone(),
    };
    if value.proxied == Some(true) {
        shown.push_str(" (proxied)");
    }
    shown
}

fn print_changes(result: &DnsRecordResult) {
    for change in &result.changes {
        let line = match &change.before {
            _ if change.action == "unchanged" => format!("= {}", show_value(&change.after)),
            Some(before) => format!("~ {} -> {}", show_value(before), show_value(&change.after)),
            None => format!("+ {}", show_value(&change.after)),
        };
        println!("{} {} {line}", change.kind, style(&change.name).bold());
    }
    for warning in &result.warnings {
        println!("{} {warning}", style("Warning:").yellow());
    }
}

fn confirm(yes: bool) -> Result<bool> {
    if yes {
        return Ok(true);
    }
    // A CI runner can hand out a terminal that nobody is watching.
    if ci::is_ci() || !std::io::stdin().is_terminal() {
        return Err(anyhow!("This writes live DNS. Pass --yes to confirm."));
    }
    Ok(dialoguer::Confirm::new()
        .with_prompt("Write these records?")
        .default(false)
        .interact()?)
}

pub(crate) async fn process_dns(
    env: Environment,
    token: &str,
    command: DnsCommands,
) -> Result<CommandResult> {
    match command {
        DnsCommands::List { domain, project } => {
            let project = project_id(env, project)?;
            let list = list_records(env, token, &project, &domain).await?;
            for record in &list.records {
                println!(
                    "{} {} {}",
                    record.kind,
                    style(&record.name).bold(),
                    show_value(&record.value)
                );
            }
            Ok(done(if list.records.is_empty() {
                "No records yet."
            } else {
                "Done."
            }))
        }
        DnsCommands::Set(args) => {
            let records = args.records()?;
            let project = project_id(env, args.project.clone())?;
            let set = |dry_run| set_records(env, token, &project, &args.domain, &records, dry_run);
            if args.dry_run {
                print_changes(&set(true).await?);
                return Ok(done("Dry run. Nothing was written."));
            }
            if !args.yes {
                // A bought name cannot be previewed, so show what was asked for.
                if list_records(env, token, &project, &args.domain)
                    .await?
                    .provider
                    == "smbcloud"
                {
                    for record in &records {
                        println!("{} {} {}", record.kind, record.name, record.content);
                    }
                } else {
                    let preview = set(true).await?;
                    print_changes(&preview);
                    if preview.created + preview.updated == 0 {
                        return Ok(done("Already up to date."));
                    }
                }
                if !confirm(false)? {
                    return Ok(done("Nothing was written."));
                }
            }
            let result = set(false).await?;
            print_changes(&result);
            println!(
                "{} created, {} updated, {} unchanged.",
                result.created, result.updated, result.unchanged
            );
            Ok(done("Done."))
        }
    }
}

pub(crate) async fn process_cloudflare(
    env: Environment,
    token: &str,
    command: CloudflareCommands,
) -> Result<CommandResult> {
    match command {
        CloudflareCommands::Connect => {
            println!("Connect Cloudflare for your team here:");
            open_integrations();
            Ok(done("Then check with `smb domains cloudflare status`."))
        }
        CloudflareCommands::Status { tenant } => {
            let state = connection(env, token, tenant_id(env, tenant)?).await?;
            Ok(done(&match state.connection {
                Some(connection) if connection.broken => {
                    "Cloudflare no longer accepts the saved sign-in. Connect again.".to_string()
                }
                Some(connection) => {
                    let accounts: Vec<&str> = connection
                        .accounts
                        .iter()
                        .map(|account| account.name.as_str())
                        .collect();
                    format!("Connected to Cloudflare. {}", accounts.join(", "))
                }
                None if state.available => "Not connected.".to_string(),
                None => "Connecting Cloudflare is not turned on yet.".to_string(),
            }))
        }
        CloudflareCommands::Disconnect { tenant, yes } => {
            if !yes {
                return Err(anyhow!("This disconnects the team. Pass --yes to confirm."));
            }
            disconnect(connection_url(env, tenant_id(env, tenant)?), token).await?;
            Ok(done("Disconnected."))
        }
    }
}

pub(crate) async fn process_namecheap(
    env: Environment,
    token: &str,
    command: NamecheapCommands,
) -> Result<CommandResult> {
    match command {
        NamecheapCommands::Connect => {
            println!("Save your team's Namecheap API login here:");
            open_integrations();
            Ok(done("Then check with `smb domains namecheap status`."))
        }
        NamecheapCommands::Status { tenant } => {
            let state = namecheap_connection(env, token, tenant_id(env, tenant)?).await?;
            Ok(done(&match (state.connection, state.client_ip) {
                (Some(login), _) => format!(
                    "Namecheap login saved: {} ({}).",
                    login.api_user, login.masked_key
                ),
                (None, Some(ip)) => format!(
                    "No Namecheap login saved. Turn on API access at Namecheap, whitelist {ip}, \
                     then run `smb domains namecheap connect`."
                ),
                (None, None) => "Using Namecheap is not turned on yet.".to_string(),
            }))
        }
        NamecheapCommands::Disconnect { tenant, yes } => {
            if !yes {
                return Err(anyhow!(
                    "This forgets the team's Namecheap login. Pass --yes to confirm."
                ));
            }
            let url = logins_url(env, tenant_id(env, tenant)?, Some("namecheap"));
            disconnect(url, token).await?;
            Ok(done("Disconnected."))
        }
    }
}

pub(crate) async fn process_godaddy(
    env: Environment,
    token: &str,
    command: GodaddyCommands,
) -> Result<CommandResult> {
    match command {
        GodaddyCommands::Connect => {
            println!("Save your team's GoDaddy API key and secret here:");
            open_integrations();
            Ok(done("Then check with `smb domains godaddy status`."))
        }
        GodaddyCommands::Status { tenant } => {
            let state = godaddy_connection(env, token, tenant_id(env, tenant)?).await?;
            Ok(done(&match state.connection {
                Some(login) => format!("GoDaddy key saved: {}.", login.api_user),
                None => "No GoDaddy key saved. Create a production key at \
                         developer.godaddy.com, then run `smb domains godaddy connect`."
                    .to_string(),
            }))
        }
        GodaddyCommands::Disconnect { tenant, yes } => {
            if !yes {
                return Err(anyhow!(
                    "This forgets the team's GoDaddy key. Pass --yes to confirm."
                ));
            }
            let url = logins_url(env, tenant_id(env, tenant)?, Some("godaddy"));
            disconnect(url, token).await?;
            Ok(done("Disconnected."))
        }
    }
}

/// Prints the address, and opens it when someone is there to see it.
fn open_integrations() {
    println!("{INTEGRATIONS_URL}");
    if !ci::is_ci() && std::io::stdout().is_terminal() {
        // The address is printed, so a missing browser is not fatal.
        if let Err(error) = open::that(INTEGRATIONS_URL) {
            println!("Could not open a browser ({error}). Open the address above.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Cli {
        #[clap(subcommand)]
        command: DnsCommands,
    }

    fn set_args(line: &[&str]) -> Result<SetArgs, clap::Error> {
        let mut argv = vec!["dns", "set", "example.com"];
        argv.extend(line);
        Cli::try_parse_from(argv).map(|cli| match cli.command {
            DnsCommands::Set(args) => args,
            DnsCommands::List { .. } => unreachable!(),
        })
    }

    #[test]
    fn one_record_comes_from_the_flags() {
        let records = set_args(&[
            "--type",
            "cname",
            "--name",
            "www",
            "--content",
            "a.example.net",
        ])
        .unwrap()
        .records()
        .unwrap();
        assert_eq!(records[0].kind, "CNAME");
        assert_eq!(records[0].name, "www");
        assert_eq!(records[0].proxied, None);
    }

    #[test]
    fn a_record_needs_a_type_and_content_or_a_file() {
        assert!(set_args(&[]).is_err());
        assert!(set_args(&["--type", "A"]).is_err());
        assert!(set_args(&["--file", "r.json", "--content", "x"]).is_err());
        assert!(set_args(&["--file", "r.json", "--name", "www"]).is_err());
        assert!(set_args(&["--file", "r.json"]).is_ok());
    }
}
