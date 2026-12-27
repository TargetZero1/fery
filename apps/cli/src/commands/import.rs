//! `fery import` command handler.

use clap::ValueEnum;
use directories::UserDirs;
use fery_core::{FeryError, ProfileStore, Result};
use fery_import::{ImportResult, import_aws_files, import_filezilla_file, import_ssh_file};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum FromSource {
    Ssh,
    Aws,
    Filezilla,
    All,
}

pub fn run(from: FromSource, path: Option<&Path>, apply: bool) -> Result<()> {
    let mut combined = ImportResult::default();
    match from {
        FromSource::Ssh => {
            let target = resolve_ssh_path(path)?;
            combined.merge(import_ssh_file(&target)?);
        }
        FromSource::Aws => {
            let (cfg, creds) = resolve_aws_paths(path)?;
            combined.merge(import_aws_files(&cfg, creds.as_deref())?);
        }
        FromSource::Filezilla => {
            let target = resolve_filezilla_path(path)?;
            combined.merge(import_filezilla_file(&target)?);
        }
        FromSource::All => {
            if let Ok(p) = resolve_ssh_path(None)
                && p.exists()
            {
                combined.merge(import_ssh_file(&p)?);
            }
            if let Ok((cfg, creds)) = resolve_aws_paths(None)
                && (cfg.exists() || creds.as_ref().is_some_and(|c| c.exists()))
            {
                combined.merge(import_aws_files(&cfg, creds.as_deref())?);
            }
            if let Ok(p) = resolve_filezilla_path(None)
                && p.exists()
            {
                combined.merge(import_filezilla_file(&p)?);
            }
        }
    }

    if combined.profiles.is_empty() {
        println!("No profiles discovered.");
    } else {
        println!(
            "Discovered {} profile(s){}:",
            combined.profiles.len(),
            if apply {
                ""
            } else {
                " (dry-run; pass --apply to save)"
            }
        );
        for profile in &combined.profiles {
            let target = profile
                .host
                .as_deref()
                .or(profile.endpoint.as_deref())
                .or(profile.bucket.as_deref())
                .unwrap_or("-");
            let port_suffix = profile.port.map(|p| format!(":{p}")).unwrap_or_default();
            println!(
                "  - {:<20} {:<7} {}{}",
                profile.name, profile.protocol, target, port_suffix
            );
        }
    }

    for warning in &combined.warnings {
        eprintln!("warning: {warning}");
    }

    if apply && !combined.profiles.is_empty() {
        let store = ProfileStore::default_location()?;
        let saved = store.upsert_many(&combined.profiles)?;
        println!("Saved {saved} profile(s) to {}", store.path().display());
    }

    Ok(())
}

fn home_dir() -> Result<PathBuf> {
    UserDirs::new()
        .map(|u| u.home_dir().to_path_buf())
        .ok_or_else(|| FeryError::Unsupported("unable to determine user home directory".into()))
}

fn resolve_ssh_path(explicit: Option<&Path>) -> Result<PathBuf> {
    match explicit {
        Some(p) => Ok(p.to_path_buf()),
        None => Ok(home_dir()?.join(".ssh").join("config")),
    }
}

fn resolve_aws_paths(explicit: Option<&Path>) -> Result<(PathBuf, Option<PathBuf>)> {
    match explicit {
        Some(p) => {
            let sibling_creds = p.parent().map(|d| d.join("credentials"));
            Ok((p.to_path_buf(), sibling_creds))
        }
        None => {
            let aws_dir = home_dir()?.join(".aws");
            Ok((aws_dir.join("config"), Some(aws_dir.join("credentials"))))
        }
    }
}

fn resolve_filezilla_path(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(p) = explicit {
        return Ok(p.to_path_buf());
    }
    let home = home_dir()?;
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return Ok(PathBuf::from(appdata)
                .join("FileZilla")
                .join("sitemanager.xml"));
        }
    }
    Ok(home
        .join(".config")
        .join("filezilla")
        .join("sitemanager.xml"))
}
