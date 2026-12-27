//! Importers that convert existing SSH, AWS/R2, and FileZilla configs into Fery profiles.

pub mod aws;
pub mod filezilla;
pub mod ssh;

use fery_core::{FeryError, RemoteProfile, Result};
use std::fs;
use std::path::Path;

/// Supported configuration import sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportSource {
    Ssh,
    Aws,
    FileZilla,
}

/// Output of parsing an external configuration file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportResult {
    pub profiles: Vec<RemoteProfile>,
    pub warnings: Vec<String>,
}

impl ImportResult {
    pub fn merge(&mut self, other: ImportResult) {
        self.profiles.extend(other.profiles);
        self.warnings.extend(other.warnings);
    }
}

/// Read and parse an SSH config file from disk.
pub fn import_ssh_file(path: &Path) -> Result<ImportResult> {
    let raw = fs::read_to_string(path).map_err(|e| FeryError::io(path, e))?;
    Ok(ssh::parse_ssh_config(&raw))
}

/// Read and parse AWS config and optional credentials files from disk.
pub fn import_aws_files(
    config_path: &Path,
    credentials_path: Option<&Path>,
) -> Result<ImportResult> {
    let config_raw = if config_path.exists() {
        fs::read_to_string(config_path).map_err(|e| FeryError::io(config_path, e))?
    } else {
        String::new()
    };
    let creds_raw = match credentials_path {
        Some(p) if p.exists() => fs::read_to_string(p).map_err(|e| FeryError::io(p, e))?,
        _ => String::new(),
    };
    Ok(aws::parse_aws_files(&config_raw, &creds_raw))
}

/// Read and parse a FileZilla `sitemanager.xml` file from disk.
pub fn import_filezilla_file(path: &Path) -> Result<ImportResult> {
    let raw = fs::read_to_string(path).map_err(|e| FeryError::io(path, e))?;
    filezilla::parse_filezilla_xml(&raw)
}
