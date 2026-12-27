//! SSH/SFTP connection configuration, auth options, and host-key verification policy.

use fery_core::{FeryError, Result};
use std::path::PathBuf;
use std::time::Duration;

/// Controls how SSH server host keys are verified during handshake.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum HostKeyPolicy {
    /// Reject unknown or mismatched host keys (recommended default).
    #[default]
    Strict,
    /// Accept a host key matching an expected SHA-256 fingerprint string.
    PinnedSha256(String),
    /// Accept any host key on first connect (explicit opt-in only).
    AcceptNew,
}

/// Authentication method passed in memory (never written back to `profiles.toml`).
#[derive(Debug, Clone)]
pub enum SftpAuth {
    Password(String),
    KeyFile {
        path: PathBuf,
        passphrase: Option<String>,
    },
}

/// Validated connection configuration for `SftpBackend`.
#[derive(Debug, Clone)]
pub struct SftpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub root: String,
    pub auth: SftpAuth,
    pub host_key_policy: HostKeyPolicy,
    pub keepalive_interval: Option<Duration>,
    pub nodelay: bool,
}

impl SftpConfig {
    pub fn new(host: impl Into<String>, username: impl Into<String>, auth: SftpAuth) -> Self {
        Self {
            host: host.into(),
            port: 22,
            username: username.into(),
            root: String::new(),
            auth,
            host_key_policy: HostKeyPolicy::Strict,
            keepalive_interval: Some(Duration::from_secs(30)),
            // ADR 003: Always disable Nagle's algorithm to avoid SFTP ack stalls.
            nodelay: true,
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.host.trim().is_empty() {
            return Err(FeryError::InvalidUri {
                uri: String::new(),
                reason: "SFTP host cannot be empty".to_string(),
            });
        }
        if self.username.trim().is_empty() {
            return Err(FeryError::Auth("SFTP username cannot be empty".to_string()));
        }
        if self.port == 0 {
            return Err(FeryError::InvalidUri {
                uri: self.host.clone(),
                reason: "SFTP port must be in 1..=65535".to_string(),
            });
        }
        Ok(())
    }

    /// Resolve a backend-relative path against `self.root` safely.
    pub fn resolve_path(&self, rel: &str) -> String {
        normalize_remote_path(&self.root, rel)
    }
}

/// Join a root prefix and relative path using POSIX slashes without duplicate separators.
pub fn normalize_remote_path(root: &str, path: &str) -> String {
    let clean_root = root.trim().trim_end_matches('/');
    let clean_path = path.trim().replace('\\', "/");
    let clean_rel = clean_path.trim_start_matches('/');

    match (clean_root.is_empty(), clean_rel.is_empty()) {
        (true, true) => ".".to_string(),
        (true, false) => clean_rel.to_string(),
        (false, true) => clean_root.to_string(),
        (false, false) => format!("{clean_root}/{clean_rel}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_enable_nodelay_and_strict_host_keys() {
        let cfg = SftpConfig::new(
            "example.com",
            "deploy",
            SftpAuth::KeyFile {
                path: PathBuf::from("~/.ssh/id_ed25519"),
                passphrase: None,
            },
        );
        assert!(cfg.nodelay);
        assert_eq!(cfg.host_key_policy, HostKeyPolicy::Strict);
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn rejects_invalid_sftp_configs() {
        let empty_host = SftpConfig::new("", "deploy", SftpAuth::Password("x".to_string()));
        assert!(empty_host.validate().is_err());

        let mut bad_port = SftpConfig::new("example.com", "u", SftpAuth::Password("x".to_string()));
        bad_port.port = 0;
        assert!(bad_port.validate().is_err());
    }

    #[test]
    fn normalizes_remote_paths_cleanly() {
        assert_eq!(normalize_remote_path("", ""), ".");
        assert_eq!(normalize_remote_path("", "/var/www"), "var/www");
        assert_eq!(
            normalize_remote_path("/var/www/", "app\\index.js"),
            "/var/www/app/index.js"
        );
        assert_eq!(normalize_remote_path("/var/www", ""), "/var/www");
    }
}
