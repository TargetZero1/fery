//! Explicit (`AUTH TLS` + `PROT P`) and opt-in implicit FTPS connection configuration.

use fery_core::{FeryError, Result};
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

/// Validated connection configuration for [`crate::FtpsBackend`].
///
/// Defaults to explicit FTPS (`AUTH TLS` + `PROT P`). Set `implicit_tls = true` for legacy
/// implicit FTPS (typically port 990); connections never silently downgrade to plaintext FTP.
/// Passwords remain strictly in memory and are redacted from `Debug` output.
#[derive(Clone)]
pub struct FtpsConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub root: String,
    /// Optional PEM certificate bundle appended to the OS root store (self-hosted/private CAs).
    pub ca_pem_path: Option<PathBuf>,
    /// Use legacy implicit TLS from the first byte (typically port 990) instead of `AUTH TLS`.
    pub implicit_tls: bool,
    pub connect_timeout: Duration,
    pub nodelay: bool,
}

impl fmt::Debug for FtpsConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FtpsConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &"[redacted]")
            .field("root", &self.root)
            .field("ca_pem_path", &self.ca_pem_path)
            .field("implicit_tls", &self.implicit_tls)
            .field("connect_timeout", &self.connect_timeout)
            .field("nodelay", &self.nodelay)
            .finish()
    }
}

impl FtpsConfig {
    pub fn new(
        host: impl Into<String>,
        username: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        Self {
            host: host.into(),
            port: 21,
            username: username.into(),
            password: password.into(),
            root: String::new(),
            ca_pem_path: None,
            implicit_tls: false,
            connect_timeout: Duration::from_secs(15),
            nodelay: true,
        }
    }

    /// Parse common profile option truthy strings (`1`, `true`, `yes`, `on`).
    pub fn parse_bool_flag(raw: &str) -> bool {
        matches!(
            raw.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    }

    pub fn validate(&self) -> Result<()> {
        if self.host.trim().is_empty() {
            return Err(FeryError::InvalidUri {
                uri: String::new(),
                reason: "FTPS host cannot be empty".to_string(),
            });
        }
        if self.username.trim().is_empty() {
            return Err(FeryError::Auth("FTPS username cannot be empty".to_string()));
        }
        if self.password.is_empty() {
            return Err(FeryError::Auth("FTPS password cannot be empty".to_string()));
        }
        if self.port == 0 {
            return Err(FeryError::InvalidUri {
                uri: self.host.clone(),
                reason: "FTPS port must be in 1..=65535".to_string(),
            });
        }
        Ok(())
    }

    /// Resolve a backend-relative path against `self.root` using POSIX slashes.
    pub fn resolve_path(&self, rel: &str) -> String {
        normalize_ftps_path(&self.root, rel)
    }

    /// Split a resolved path into `(parent_dir, file_name)` for directory-listing fallbacks.
    pub(crate) fn split_parent_and_name(path: &str) -> (String, String) {
        let trimmed = path.trim_end_matches('/');
        match trimmed.rsplit_once('/') {
            Some(("", name)) => ("/".to_string(), name.to_string()),
            Some((parent, name)) => (parent.to_string(), name.to_string()),
            None => ("".to_string(), trimmed.to_string()),
        }
    }
}

/// Join a root prefix and relative path using POSIX slashes without duplicate separators.
pub fn normalize_ftps_path(root: &str, path: &str) -> String {
    let clean_root = root.trim().trim_end_matches('/');
    let clean_path = path.trim().replace('\\', "/");
    let clean_rel = clean_path.trim_start_matches('/');

    match (clean_root.is_empty(), clean_rel.is_empty()) {
        (true, true) => "".to_string(),
        (true, false) => clean_rel.to_string(),
        (false, true) => clean_root.to_string(),
        (false, false) => format!("{clean_root}/{clean_rel}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_redacts_password() {
        let cfg = FtpsConfig::new("ftp.example.com", "alice", "super-secret-value");
        let rendered = format!("{cfg:?}");
        assert!(!rendered.contains("super-secret-value"));
        assert!(rendered.contains("[redacted]"));
    }

    #[test]
    fn validates_required_fields() {
        let ok = FtpsConfig::new("ftp.example.com", "alice", "pw");
        assert!(ok.validate().is_ok());

        let mut bad_port = ok.clone();
        bad_port.port = 0;
        assert!(bad_port.validate().is_err());

        assert!(FtpsConfig::new("", "alice", "pw").validate().is_err());
        assert!(
            FtpsConfig::new("ftp.example.com", "", "pw")
                .validate()
                .is_err()
        );
        assert!(
            FtpsConfig::new("ftp.example.com", "alice", "")
                .validate()
                .is_err()
        );
    }

    #[test]
    fn normalizes_paths_cleanly() {
        assert_eq!(normalize_ftps_path("", ""), "");
        assert_eq!(normalize_ftps_path("", "/uploads/a.bin"), "uploads/a.bin");
        assert_eq!(normalize_ftps_path("/srv/", "sub\\f.txt"), "/srv/sub/f.txt");
        assert_eq!(normalize_ftps_path("/srv", ""), "/srv");
    }

    #[test]
    fn parse_bool_flag_accepts_common_truthy_values() {
        for truthy in ["1", "true", "TRUE", " yes ", "On"] {
            assert!(FtpsConfig::parse_bool_flag(truthy), "expected {truthy:?}");
        }
        for falsy in ["", "0", "false", "no", "off", "maybe"] {
            assert!(!FtpsConfig::parse_bool_flag(falsy), "expected !{falsy:?}");
        }
    }
}
