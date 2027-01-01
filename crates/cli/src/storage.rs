//! `smb storage`: a project's smbCloud Storage app, its server key and its
//! buckets. The same calls back the `storage_*` MCP tools, except the key: it
//! is shown once, so it goes to a file and never into a transcript.

use crate::{
    cli::CommandResult,
    flags::{authorized, done, error_message, project_id, send},
    gresiq::{refuse_existing, write_private},
    token::get_smb_token::get_smb_token,
};
use anyhow::{anyhow, Result};
use clap::Subcommand;
use console::style;
use reqwest::{Client, RequestBuilder};
use serde_json::json;
use smbcloud_model::storage::{StorageApp, StorageServerKey};
use smbcloud_network::environment::Environment;
use smbcloud_networking::smb_base_url_builder;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum Commands {
    #[clap(about = "Show the project's Storage app, with its buckets and usage.")]
    Show {
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
    },
    #[clap(about = "Create the project's Storage app. A project has at most one.")]
    Create {
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
    },
    #[clap(
        about = "Issue a new s6n_ server key for a trusted backend. The previous key stops working."
    )]
    RotateKey {
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
        #[clap(long, help = "File to write the key to (mode 0600). Required.")]
        output: PathBuf,
    },
    #[clap(about = "Create or delete a bucket.")]
    Bucket {
        #[clap(subcommand)]
        command: BucketCommands,
    },
}

#[derive(Subcommand)]
pub enum BucketCommands {
    #[clap(about = "Create a bucket: 3 to 63 lowercase letters, digits and hyphens.")]
    Create {
        name: String,
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
    },
    #[clap(about = "Delete an empty bucket.")]
    Delete {
        name: String,
        #[clap(short, long, help = "Project id. Defaults to the selected project.")]
        project: Option<String>,
    },
}

pub async fn process_storage(env: Environment, commands: Commands) -> Result<CommandResult> {
    let token = get_smb_token(env)?;
    match commands {
        Commands::Show { project } => {
            print_app(&get_app(env, &token, &project_id(env, project)?).await?);
            Ok(done("Done."))
        }
        Commands::Create { project } => {
            print_app(&create_app(env, &token, &project_id(env, project)?).await?);
            Ok(done("The project has a Storage app."))
        }
        Commands::RotateKey { project, output } => {
            // Checked first: once rotated, the old key is dead.
            refuse_existing(&output)?;
            let key = rotate_key(env, &token, &project_id(env, project)?).await?;
            write_private(&output, &format!("{}\n", key.server_key))?;
            Ok(done(&format!(
                "New server key written to {}. The previous key no longer works.",
                output.display()
            )))
        }
        Commands::Bucket { command } => match command {
            BucketCommands::Create { name, project } => {
                create_bucket(env, &token, &project_id(env, project)?, &name).await?;
                Ok(done(&format!("Bucket {name} created.")))
            }
            BucketCommands::Delete { name, project } => {
                delete_bucket(env, &token, &project_id(env, project)?, &name).await?;
                Ok(done(&format!("Bucket {name} deleted.")))
            }
        },
    }
}

fn app_url(env: Environment, project_id: &str, suffix: &[&str]) -> String {
    let mut builder = smb_base_url_builder(env, crate::client());
    builder.add_route("v1/storage/projects");
    builder.add_route(project_id);
    for part in suffix {
        builder.add_route(part);
    }
    builder.build()
}

pub(crate) async fn get_app(env: Environment, token: &str, project: &str) -> Result<StorageApp> {
    let url = app_url(env, project, &["app"]);
    send(authorized(Client::new().get(url), token)).await
}

pub(crate) async fn create_app(env: Environment, token: &str, project: &str) -> Result<StorageApp> {
    let url = app_url(env, project, &["app"]);
    send(authorized(Client::new().post(url), token)).await
}

async fn rotate_key(env: Environment, token: &str, project: &str) -> Result<StorageServerKey> {
    let url = app_url(env, project, &["app", "server_key"]);
    send(authorized(Client::new().post(url), token)).await
}

pub(crate) async fn create_bucket(
    env: Environment,
    token: &str,
    project: &str,
    name: &str,
) -> Result<()> {
    let url = app_url(env, project, &["buckets"]);
    let builder = authorized(Client::new().post(url), token).json(&json!({ "name": name }));
    send::<serde_json::Value>(builder).await?;
    Ok(())
}

pub(crate) async fn delete_bucket(
    env: Environment,
    token: &str,
    project: &str,
    name: &str,
) -> Result<()> {
    // The name becomes part of the path, so nothing but a bucket name may pass.
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(anyhow!(
            "A bucket name is lowercase letters, digits and hyphens."
        ));
    }
    let url = app_url(env, project, &["buckets", name]);
    expect_empty(authorized(Client::new().delete(url), token)).await
}

/// A request whose success has no body.
async fn expect_empty(builder: RequestBuilder) -> Result<()> {
    let response = builder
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

fn print_app(app: &StorageApp) {
    println!(
        "{}  project {}{}",
        style(&app.name).bold(),
        app.project_id,
        if app.status == 0 { "" } else { "  (suspended)" }
    );
    match &app.server_key_last4 {
        Some(last4) => println!("Server key: …{last4}"),
        None => println!("Server key: none yet (smb storage rotate-key)"),
    }
    for bucket in &app.buckets {
        println!(
            "Bucket {}: {} objects, {} bytes",
            bucket.name, bucket.objects, bucket.bytes
        );
    }
    for scope in &app.scopes {
        println!(
            "Scope {}: {} bytes of files, {} stored",
            scope.name, scope.logical_bytes, scope.stored_bytes
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bucket_name_cannot_reach_another_path() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        for name in ["", "../app", "a/b", "a?b", "A"] {
            let refused = runtime.block_on(delete_bucket(Environment::Dev, "t", "1", name));
            assert!(refused.is_err(), "{name}");
        }
    }

    #[test]
    fn an_app_is_read_as_storage_sends_it() {
        let app: StorageApp = serde_json::from_value(json!({
            "id": "0b0e", "project_id": 7, "name": "models", "status": 0,
            "server_key_last4": null,
            "buckets": [{ "name": "files", "objects": 1, "bytes": 2 }],
            "scopes": [{ "name": "a", "quota_bytes": null, "logical_bytes": 3, "stored_bytes": 2 }]
        }))
        .unwrap();
        assert_eq!(app.buckets[0].bytes, 2);
        assert_eq!(app.scopes[0].logical_bytes, 3);
    }
}
