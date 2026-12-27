//! Core protocol, profile, directory entry, and transfer progress models.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

/// Supported storage and file-transfer protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Local,
    Sftp,
    S3,
    R2,
    B2,
    Minio,
    Gcs,
    Azblob,
    Webdav,
    Ftps,
}

impl Protocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Sftp => "sftp",
            Self::S3 => "s3",
            Self::R2 => "r2",
            Self::B2 => "b2",
            Self::Minio => "minio",
            Self::Gcs => "gcs",
            Self::Azblob => "azblob",
            Self::Webdav => "webdav",
            Self::Ftps => "ftps",
        }
    }

    pub fn default_port(self) -> Option<u16> {
        match self {
            Self::Sftp => Some(22),
            Self::Ftps => Some(21),
            Self::Webdav => Some(443),
            Self::Local
            | Self::S3
            | Self::R2
            | Self::B2
            | Self::Minio
            | Self::Gcs
            | Self::Azblob => None,
        }
    }
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Non-secret credential reference stored inside `profiles.toml`.
///
/// Fery intentionally does NOT persist raw passwords or secret keys to disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AuthRef {
    #[default]
    None,
    SshKeyFile {
        path: PathBuf,
    },
    SshAgent,
    AwsProfile {
        profile: String,
    },
    EnvVar {
        var: String,
    },
    KeychainRef {
        service: String,
        account: String,
    },
}

/// Saved connection profile persisted in `profiles.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteProfile {
    pub name: String,
    pub protocol: Protocol,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bucket: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(default)]
    pub auth: AuthRef,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, String>,
}

impl RemoteProfile {
    pub fn new(name: impl Into<String>, protocol: Protocol) -> Self {
        Self {
            name: name.into(),
            protocol,
            host: None,
            port: None,
            username: None,
            bucket: None,
            region: None,
            endpoint: None,
            root: None,
            auth: AuthRef::None,
            options: BTreeMap::new(),
        }
    }
}

/// Kind of remote or local filesystem entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    File,
    Dir,
    Other,
}

/// Normalized metadata entry returned by `StorageBackend::list` and `stat`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub path: String,
    pub name: String,
    pub kind: EntryKind,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_epoch_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.kind == EntryKind::Dir
    }

    pub fn is_file(&self) -> bool {
        self.kind == EntryKind::File
    }
}

/// Incremental transfer progress snapshot emitted during copy operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferProgress {
    pub files_total: u64,
    pub files_done: u64,
    pub bytes_total: u64,
    pub bytes_done: u64,
    pub current_path: String,
}

/// Final summary returned when a transfer job completes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferSummary {
    pub files_transferred: u64,
    pub bytes_transferred: u64,
    pub elapsed: Duration,
    pub verified: bool,
}

impl TransferSummary {
    pub fn throughput_mib_per_sec(&self) -> f64 {
        let secs = self.elapsed.as_secs_f64();
        if secs <= 0.0 {
            return 0.0;
        }
        (self.bytes_transferred as f64 / (1024.0 * 1024.0)) / secs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throughput_handles_zero_elapsed() {
        let summary = TransferSummary {
            files_transferred: 1,
            bytes_transferred: 1024,
            elapsed: Duration::ZERO,
            verified: true,
        };
        assert_eq!(summary.throughput_mib_per_sec(), 0.0);
    }

    #[test]
    fn auth_ref_defaults_to_none_and_roundtrips_toml() {
        let profile = RemoteProfile::new("prod", Protocol::Sftp);
        let serialized = toml::to_string(&profile).expect("serialize");
        let parsed: RemoteProfile = toml::from_str(&serialized).expect("deserialize");
        assert_eq!(parsed, profile);
        assert_eq!(parsed.auth, AuthRef::None);
    }
}
