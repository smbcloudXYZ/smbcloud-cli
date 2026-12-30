//! `smb analytics`: GresIQ Analytics, a project's websites and apps.
//! The same calls back the `analytics_*` MCP tools.

use crate::{
    cli::CommandResult,
    flags::{authorized, done, error_message, project_id, send},
    session_config,
    token::get_smb_token::get_smb_token,
};
use anyhow::{anyhow, Result};
use clap::Subcommand;
use console::style;
use reqwest::Client;
use smbcloud_model::analytics::{
    AnalyticsReport, AnalyticsReportEnvelope, AnalyticsReportQuery, AnalyticsSite,
    AnalyticsSiteEnvelope, AnalyticsSiteInput, AnalyticsSiteList, AnalyticsValue,
};
use smbcloud_network::environment::Environment;
use smbcloud_networking::smb_base_url_builder;

/// How many rows of each dimension the plain-text report prints.
const PRINTED_ROWS: usize = 10;

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "Manage the websites and apps whose use is counted.")]
    Sites {
        #[clap(subcommand)]
        command: SiteCommands,
    },
    #[clap(about = "Show a site's or app's views, visitors, campaigns and clicks.")]
    Report {
        #[clap(long, help = "Site id, from `smb analytics sites list`.")]
        site: String,
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
        #[clap(long, help = "First UTC day, YYYY-MM-DD. Defaults to 30 days back.")]
        from: Option<String>,
        #[clap(long, help = "Last UTC day, YYYY-MM-DD. Defaults to today.")]
        to: Option<String>,
        #[clap(long, help = "Only visits with this utm_source.")]
        utm_source: Option<String>,
        #[clap(long, help = "Only visits with this utm_medium.")]
        utm_medium: Option<String>,
        #[clap(long, help = "Only visits with this utm_campaign.")]
        utm_campaign: Option<String>,
        #[clap(
            long,
            help = "Only an app's events from this platform, such as android."
        )]
        platform: Option<String>,
        #[clap(long, help = "Only an app's events from this version.")]
        app_version: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum SiteCommands {
    #[clap(about = "List a project's sites.")]
    List {
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
    },
    #[clap(about = "Add a website or an app.")]
    Create {
        #[clap(long)]
        name: String,
        #[clap(
            long,
            required_unless_present = "app_identifiers",
            value_delimiter = ',',
            help = "Host names it is served on, comma separated."
        )]
        hostnames: Option<Vec<String>>,
        #[clap(
            long,
            value_delimiter = ',',
            help = "Bundle or package identifiers of the app, comma separated."
        )]
        app_identifiers: Option<Vec<String>>,
        #[clap(short, long)]
        project: Option<String>,
    },
    #[clap(about = "Change a site. Only the options you pass are changed.")]
    Update {
        id: String,
        #[clap(long)]
        name: Option<String>,
        #[clap(
            long,
            value_delimiter = ',',
            help = "Host names, comma separated. Replaces the list."
        )]
        hostnames: Option<Vec<String>>,
        #[clap(
            long,
            value_delimiter = ',',
            help = "App identifiers, comma separated. Replaces the list."
        )]
        app_identifiers: Option<Vec<String>>,
        #[clap(short, long)]
        project: Option<String>,
    },
    #[clap(about = "Delete a site and everything counted for it.")]
    Delete {
        id: String,
        #[clap(short, long)]
        project: Option<String>,
        #[clap(long, help = "Confirm the deletion.")]
        yes: bool,
    },
}

pub async fn process_analytics(env: Environment, commands: Commands) -> Result<CommandResult> {
    let token = get_smb_token(env)?;
    match commands {
        Commands::Sites { command } => process_sites(env, &token, command).await,
        Commands::Report {
            site,
            project,
            from,
            to,
            utm_source,
            utm_medium,
            utm_campaign,
            platform,
            app_version,
        } => {
            let query = AnalyticsReportQuery {
                from,
                to,
                utm_source,
                utm_medium,
                utm_campaign,
                platform,
                app_version,
            };
            let project = project_id(env, project)?;
            print_report(&report(env, &token, &project, &site, &query).await?);
            Ok(done("Done."))
        }
    }
}

async fn process_sites(
    env: Environment,
    token: &str,
    command: SiteCommands,
) -> Result<CommandResult> {
    match command {
        SiteCommands::List { project } => {
            let sites = list_sites(env, token, &project_id(env, project)?).await?;
            sites.iter().for_each(print_site);
            Ok(done(if sites.is_empty() {
                "No sites yet."
            } else {
                "Done."
            }))
        }
        SiteCommands::Create {
            name,
            hostnames,
            app_identifiers,
            project,
        } => {
            let input = AnalyticsSiteInput {
                name: Some(name),
                hostnames,
                app_identifiers,
            };
            let site = create_site(env, token, &project_id(env, project)?, &input).await?;
            print_site(&site);
            if !site.hostnames.is_empty() {
                println!("\n{}", script_tag(&site.id));
            }
            Ok(done("Site created."))
        }
        SiteCommands::Update {
            id,
            name,
            hostnames,
            app_identifiers,
            project,
        } => {
            let input = AnalyticsSiteInput {
                name,
                hostnames,
                app_identifiers,
            };
            if input == AnalyticsSiteInput::default() {
                return Err(anyhow!("Pass --name, --hostnames or --app-identifiers."));
            }
            let site = update_site(env, token, &project_id(env, project)?, &id, &input).await?;
            print_site(&site);
            Ok(done("Site updated."))
        }
        SiteCommands::Delete { id, project, yes } => {
            if !yes {
                return Err(anyhow!(
                    "This deletes the site `{id}` and its numbers. Pass --yes to confirm."
                ));
            }
            delete_site(env, token, &project_id(env, project)?, &id).await?;
            Ok(done("Site deleted."))
        }
    }
}

/// The tag a page adds to be counted.
pub(crate) fn script_tag(site_id: &str) -> String {
    format!(
        "<script defer src=\"https://api.smbcloud.xyz/gresiq/v1/analytics/script.js\" data-site=\"{site_id}\"></script>"
    )
}

fn analytics_url(
    env: Environment,
    project_id: &str,
    routes: &[&str],
    params: &[(&str, &str)],
) -> Result<String> {
    let mut builder = smb_base_url_builder(env, crate::client());
    builder.add_route("v1/projects");
    builder.add_route(project_id);
    builder.add_route("analytics");
    for route in routes {
        builder.add_route(route);
    }
    let tenant_id = session_config::current_tenant_id(env)?;
    if let Some(tenant_id) = &tenant_id {
        builder.add_param("tenant_id", tenant_id);
    }
    let url = builder.build();
    // Report values are free text, so they are encoded rather than pasted in.
    let mut url = reqwest::Url::parse(&url)?;
    if !params.is_empty() {
        url.query_pairs_mut().extend_pairs(params);
    }
    Ok(url.into())
}

pub(crate) async fn list_sites(
    env: Environment,
    token: &str,
    project: &str,
) -> Result<Vec<AnalyticsSite>> {
    let url = analytics_url(env, project, &["sites"], &[])?;
    let builder = authorized(Client::new().get(url), token);
    Ok(send::<AnalyticsSiteList>(builder).await?.sites)
}

pub(crate) async fn create_site(
    env: Environment,
    token: &str,
    project: &str,
    input: &AnalyticsSiteInput,
) -> Result<AnalyticsSite> {
    let url = analytics_url(env, project, &["sites"], &[])?;
    let builder = authorized(Client::new().post(url), token).json(input);
    Ok(send::<AnalyticsSiteEnvelope>(builder).await?.site)
}

pub(crate) async fn update_site(
    env: Environment,
    token: &str,
    project: &str,
    id: &str,
    input: &AnalyticsSiteInput,
) -> Result<AnalyticsSite> {
    let url = analytics_url(env, project, &["sites", id], &[])?;
    let builder = authorized(Client::new().patch(url), token).json(input);
    Ok(send::<AnalyticsSiteEnvelope>(builder).await?.site)
}

pub(crate) async fn delete_site(
    env: Environment,
    token: &str,
    project: &str,
    id: &str,
) -> Result<()> {
    let url = analytics_url(env, project, &["sites", id], &[])?;
    let response = authorized(Client::new().delete(url), token)
        .send()
        .await
        .map_err(|error| anyhow!("Couldn't reach smbCloud: {error}"))?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    Err(anyhow!(error_message(
        status.as_u16(),
        &response.text().await?
    )))
}

fn report_params<'a>(site: &'a str, query: &'a AnalyticsReportQuery) -> Vec<(&'a str, &'a str)> {
    let mut params = vec![("site", site)];
    for (name, value) in [
        ("from", &query.from),
        ("to", &query.to),
        ("utm_source", &query.utm_source),
        ("utm_medium", &query.utm_medium),
        ("utm_campaign", &query.utm_campaign),
        ("platform", &query.platform),
        ("app_version", &query.app_version),
    ] {
        if let Some(value) = value {
            params.push((name, value.as_str()));
        }
    }
    params
}

pub(crate) async fn report(
    env: Environment,
    token: &str,
    project: &str,
    site: &str,
    query: &AnalyticsReportQuery,
) -> Result<AnalyticsReport> {
    let url = analytics_url(env, project, &["report"], &report_params(site, query))?;
    let builder = authorized(Client::new().get(url), token);
    Ok(send::<AnalyticsReportEnvelope>(builder).await?.report)
}

fn print_site(site: &AnalyticsSite) {
    println!(
        "{} {} ({})",
        site.id,
        style(&site.name).bold(),
        [site.hostnames.as_slice(), site.app_identifiers.as_slice()]
            .concat()
            .join(", ")
    );
}

fn print_report(report: &AnalyticsReport) {
    println!(
        "\n{} {} to {}",
        style(&report.site.name).bold().underlined(),
        report.from,
        report.to
    );
    if report.complete_from != report.from {
        println!(
            "Filtered numbers only reach back to {}.",
            report.complete_from
        );
    }
    println!(
        "{} page views, {} daily visitors, {} clicks",
        report.totals.pageviews, report.totals.daily_visitors, report.totals.clicks
    );
    for (dimension, rows) in &report.top {
        print_top(dimension, rows);
    }
}

fn print_top(dimension: &str, rows: &[AnalyticsValue]) {
    if rows.is_empty() {
        return;
    }
    println!("\n{}", style(dimension).cyan());
    for row in rows.iter().take(PRINTED_ROWS) {
        println!(
            "{:>7} views {:>7} visitors {:>7} clicks  {}",
            row.counts.pageviews, row.counts.daily_visitors, row.counts.clicks, row.value
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_given_filters_are_sent() {
        let query = AnalyticsReportQuery {
            utm_campaign: Some("auth_host_root".into()),
            ..Default::default()
        };
        assert_eq!(
            report_params("abc", &query),
            vec![("site", "abc"), ("utm_campaign", "auth_host_root")]
        );
    }
}
