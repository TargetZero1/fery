//! `fery profiles` command handlers.

use clap::Subcommand;
use fery_core::{ProfileStore, Result};

#[derive(Debug, Subcommand)]
pub enum ProfilesAction {
    /// List all saved connection profiles
    List,
    /// Show details for a single saved profile
    Show { name: String },
    /// Remove a saved profile
    Remove { name: String },
}

pub fn run(action: ProfilesAction) -> Result<()> {
    let store = ProfileStore::default_location()?;
    match action {
        ProfilesAction::List => {
            let profiles = store.load_all()?;
            if profiles.is_empty() {
                println!(
                    "No saved profiles yet (store: {}). Run `fery import` to get started.",
                    store.path().display()
                );
                return Ok(());
            }
            for p in profiles {
                let target = p
                    .host
                    .as_deref()
                    .or(p.endpoint.as_deref())
                    .or(p.bucket.as_deref())
                    .unwrap_or("-");
                println!("{:<20} {:<7} {}", p.name, p.protocol, target);
            }
        }
        ProfilesAction::Show { name } => {
            let profile = store.get(&name)?;
            println!("name:     {}", profile.name);
            println!("protocol: {}", profile.protocol);
            if let Some(host) = profile.host {
                println!("host:     {host}");
            }
            if let Some(port) = profile.port {
                println!("port:     {port}");
            }
            if let Some(user) = profile.username {
                println!("username: {user}");
            }
            if let Some(ep) = profile.endpoint {
                println!("endpoint: {ep}");
            }
            if let Some(region) = profile.region {
                println!("region:   {region}");
            }
            if let Some(root) = profile.root {
                println!("root:     {root}");
            }
            println!("auth:     {:?}", profile.auth);
        }
        ProfilesAction::Remove { name } => {
            let removed = store.remove(&name)?;
            println!("Removed profile '{}'.", removed.name);
        }
    }
    Ok(())
}
