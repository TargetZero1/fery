//! `fery ls`, `stat`, `mkdir`, `rm`, and `cp` command handlers.

use fery_cloud::{AzblobConfig, CloudBackend, GcsConfig, S3Config, WebdavConfig};
use fery_core::{
    AuthRef, EntryKind, FeryError, FeryUri, KeychainStore, ProfileStore, Protocol, RemoteProfile,
    Result, StorageBackend,
};
use fery_ftps::{FtpsBackend, FtpsConfig};
use fery_sftp::{HostKeyPolicy, SftpAuth, SftpBackend, SftpConfig};
use fery_transfer::{SyncAction, SyncEngine, SyncOptions, TransferEngine, TransferOptions};
use std::path::PathBuf;
use std::sync::Arc;

pub async fn ls(raw: &str) -> Result<()> {
    let (backend, path) = resolve_backend(raw).await?;
    let mut entries = backend.list(&path).await?;
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    for entry in entries {
        let kind = match entry.kind {
            EntryKind::Dir => "d",
            EntryKind::File => "-",
            EntryKind::Other => "?",
        };
        println!("{kind} {:>10}  {}", entry.size, entry.name);
    }
    Ok(())
}

pub async fn stat(raw: &str) -> Result<()> {
    let (backend, path) = resolve_backend(raw).await?;
    let entry = backend.stat(&path).await?;
    println!("path:     {}", entry.path);
    println!("name:     {}", entry.name);
    println!("kind:     {:?}", entry.kind);
    println!("size:     {} bytes", entry.size);
    if let Some(ts) = entry.modified_epoch_secs {
        println!("modified: {ts}");
    }
    if let Some(etag) = entry.etag {
        println!("etag:     {etag}");
    }
    Ok(())
}

pub async fn mkdir(raw: &str) -> Result<()> {
    let (backend, path) = resolve_backend(raw).await?;
    backend.mkdir(&path).await?;
    println!("Created directory: {raw}");
    Ok(())
}

pub async fn rm(raw: &str) -> Result<()> {
    let (backend, path) = resolve_backend(raw).await?;
    backend.delete(&path).await?;
    println!("Removed: {raw}");
    Ok(())
}

/// Parse a human-friendly aggregate bandwidth rate in bytes/sec (e.g. `512K`, `2M`, `1G`).
///
/// Bare integers default to `KiB/s`, matching `rclone --bwlimit`.
pub fn parse_bandwidth_limit(raw: &str) -> Result<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(FeryError::InvalidUri {
            uri: raw.to_string(),
            reason: "bandwidth limit cannot be empty".into(),
        });
    }
    let digit_end = trimmed
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let (digits, suffix) = trimmed.split_at(digit_end);
    if digits.is_empty() {
        return Err(FeryError::InvalidUri {
            uri: raw.to_string(),
            reason: "bandwidth limit must start with a positive integer (e.g. 512K, 2M, 1G)".into(),
        });
    }
    let value = digits.parse::<u64>().map_err(|_| FeryError::InvalidUri {
        uri: raw.to_string(),
        reason: "bandwidth limit number overflows u64".into(),
    })?;
    if value == 0 {
        return Err(FeryError::InvalidUri {
            uri: raw.to_string(),
            reason: "bandwidth limit must be greater than zero".into(),
        });
    }
    let mult: u64 = match suffix.trim().to_ascii_lowercase().as_str() {
        "b" => 1,
        "" | "k" | "ki" | "kb" | "kib" => 1024,
        "m" | "mi" | "mb" | "mib" => 1024 * 1024,
        "g" | "gi" | "gb" | "gib" => 1024 * 1024 * 1024,
        other => {
            return Err(FeryError::InvalidUri {
                uri: raw.to_string(),
                reason: format!("unsupported bandwidth suffix '{other}' (use B, K, M, or G)"),
            });
        }
    };
    value
        .checked_mul(mult)
        .ok_or_else(|| FeryError::InvalidUri {
            uri: raw.to_string(),
            reason: "bandwidth limit overflows bytes/sec range".into(),
        })
}

pub async fn cp(
    src_raw: &str,
    dst_raw: &str,
    parallel: usize,
    verify: bool,
    bandwidth: Option<&str>,
    checkpoint: Option<PathBuf>,
) -> Result<()> {
    let max_bytes_per_sec = bandwidth.map(parse_bandwidth_limit).transpose()?;
    let (src_backend, src_path) = resolve_backend(src_raw).await?;
    let (dst_backend, dst_path) = resolve_backend(dst_raw).await?;

    let summary = TransferEngine::copy_tree(
        src_backend,
        &src_path,
        dst_backend,
        &dst_path,
        TransferOptions {
            concurrency: parallel,
            verify_integrity: verify,
            max_bytes_per_sec,
            checkpoint_path: checkpoint,
        },
        None,
    )
    .await?;

    println!(
        "Transferred {} file(s) ({} bytes) in {:.1} ms ({:.2} MiB/s){}",
        summary.files_transferred,
        summary.bytes_transferred,
        summary.elapsed.as_secs_f64() * 1000.0,
        summary.throughput_mib_per_sec(),
        if summary.verified {
            " [BLAKE3 verified]"
        } else {
            ""
        }
    );
    Ok(())
}

pub async fn sync(
    src_raw: &str,
    dst_raw: &str,
    apply: bool,
    delete: bool,
    verify: bool,
    parallel: usize,
) -> Result<()> {
    let (src_backend, src_path) = resolve_backend(src_raw).await?;
    let (dst_backend, dst_path) = resolve_backend(dst_raw).await?;
    let opts = SyncOptions {
        verify_hash: verify,
        delete_extra: delete,
        concurrency: parallel,
        verify_integrity: verify,
        max_bytes_per_sec: None,
    };

    let plan = SyncEngine::diff(
        src_backend.as_ref(),
        &src_path,
        dst_backend.as_ref(),
        &dst_path,
        &opts,
    )
    .await?;
    let (up, upd, skip, del) = plan.counts();
    println!(
        "Sync plan: +{up} upload, ~{upd} update, ={skip} skip, -{del} delete ({} bytes)",
        plan.transfer_bytes()
    );
    for item in &plan.items {
        if item.action == SyncAction::Skip {
            continue;
        }
        let tag = match item.action {
            SyncAction::Upload => "+",
            SyncAction::Update => "~",
            SyncAction::Skip => "=",
            SyncAction::DeleteExtra => "-",
        };
        println!("  {tag} {}", item.rel_path);
    }

    if !apply {
        println!("Dry-run only. Re-run with --apply to execute.");
        return Ok(());
    }

    let summary = SyncEngine::apply(src_backend, dst_backend, &plan, opts, None, None).await?;
    println!(
        "Applied sync: {} file(s) ({} bytes) in {:.1} ms ({:.2} MiB/s){}",
        summary.files_transferred,
        summary.bytes_transferred,
        summary.elapsed.as_secs_f64() * 1000.0,
        summary.throughput_mib_per_sec(),
        if summary.verified {
            " [BLAKE3 verified]"
        } else {
            ""
        }
    );
    Ok(())
}

async fn resolve_backend(raw: &str) -> Result<(Arc<dyn StorageBackend>, String)> {
    let uri = FeryUri::parse(raw)?;
    match uri {
        FeryUri::Local { path } => {
            let pb = PathBuf::from(&path);
            let abs = if pb.is_absolute() {
                pb
            } else {
                std::env::current_dir()
                    .map_err(|e| FeryError::io(".", e))?
                    .join(pb)
            };
            if abs.is_file() {
                let parent = abs.parent().ok_or_else(|| FeryError::InvalidUri {
                    uri: raw.to_string(),
                    reason: "file has no parent directory".into(),
                })?;
                let file_name = abs
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or_else(|| FeryError::InvalidUri {
                        uri: raw.to_string(),
                        reason: "invalid file name".into(),
                    })?
                    .to_string();
                let backend = CloudBackend::local(parent)?;
                Ok((Arc::new(backend), file_name))
            } else {
                let backend = CloudBackend::local(&abs)?;
                Ok((Arc::new(backend), String::new()))
            }
        }
        FeryUri::Profile { name, path } => {
            let store = ProfileStore::default_location()?;
            let profile = store.get(&name)?;
            let backend = backend_from_profile(&profile).await?;
            Ok((backend, path))
        }
        FeryUri::Remote {
            protocol,
            host,
            path,
            ..
        } => Err(FeryError::Unsupported(format!(
            "direct {protocol}://{host} URI requires a saved profile (`profile://<name>/{path}`) so credentials stay out of shell history"
        ))),
    }
}

pub(super) async fn backend_from_profile(
    profile: &RemoteProfile,
) -> Result<Arc<dyn StorageBackend>> {
    match profile.protocol {
        Protocol::Local => {
            let root = profile.root.as_deref().unwrap_or(".");
            Ok(Arc::new(CloudBackend::local(root)?))
        }
        Protocol::S3 | Protocol::R2 | Protocol::B2 | Protocol::Minio => {
            let bucket = profile
                .bucket
                .clone()
                .ok_or_else(|| FeryError::InvalidUri {
                    uri: profile.name.clone(),
                    reason: "object storage profile requires `bucket`".into(),
                })?;
            let (mut ak, mut sk) = (
                std::env::var("AWS_ACCESS_KEY_ID").ok(),
                std::env::var("AWS_SECRET_ACCESS_KEY").ok(),
            );
            if let AuthRef::KeychainRef { service, account } = &profile.auth {
                let raw = KeychainStore::get_secret(service, account)?;
                let (k, s) = KeychainStore::parse_key_pair(&raw).ok_or_else(|| {
                    FeryError::Auth(
                        "S3 keychain secret must be formatted as ACCESS_KEY:SECRET_KEY".into(),
                    )
                })?;
                ak = Some(k);
                sk = Some(s);
            }
            let backend = CloudBackend::s3(
                profile.protocol.as_str(),
                S3Config {
                    bucket,
                    region: profile.region.clone(),
                    endpoint: profile.endpoint.clone(),
                    root: profile.root.clone(),
                    access_key_id: ak,
                    secret_access_key: sk,
                },
            )?;
            Ok(Arc::new(backend))
        }
        Protocol::Webdav => {
            let endpoint = profile
                .endpoint
                .clone()
                .or_else(|| profile.host.clone())
                .ok_or_else(|| FeryError::InvalidUri {
                    uri: profile.name.clone(),
                    reason: "webdav profile requires `endpoint` or `host`".into(),
                })?;
            let password = match &profile.auth {
                AuthRef::EnvVar { var } => std::env::var(var).ok(),
                AuthRef::KeychainRef { service, account } => {
                    Some(KeychainStore::get_secret(service, account)?)
                }
                _ => None,
            };
            let backend = CloudBackend::webdav(WebdavConfig {
                endpoint,
                root: profile.root.clone(),
                username: profile.username.clone(),
                password,
            })?;
            Ok(Arc::new(backend))
        }
        Protocol::Sftp => {
            let host = profile.host.clone().ok_or_else(|| FeryError::InvalidUri {
                uri: profile.name.clone(),
                reason: "SFTP profile requires `host`".into(),
            })?;
            let username = profile
                .username
                .clone()
                .ok_or_else(|| FeryError::Auth("SFTP profile requires `username`".into()))?;
            let auth = match &profile.auth {
                AuthRef::SshKeyFile { path } => SftpAuth::KeyFile {
                    path: path.clone(),
                    passphrase: None,
                },
                AuthRef::EnvVar { var } => {
                    let pw = std::env::var(var).map_err(|_| {
                        FeryError::Auth(format!("environment variable '{var}' is not set"))
                    })?;
                    SftpAuth::Password(pw)
                }
                AuthRef::KeychainRef { service, account } => {
                    let pw = KeychainStore::get_secret(service, account)?;
                    SftpAuth::Password(pw)
                }
                other => {
                    return Err(FeryError::Auth(format!(
                        "SFTP auth mode '{other:?}' is not yet configured for CLI connections"
                    )));
                }
            };
            let mut cfg = SftpConfig::new(host, username, auth);
            if let Some(port) = profile.port {
                cfg.port = port;
            }
            if let Some(root) = &profile.root {
                cfg.root = root.clone();
            }
            cfg.host_key_policy = HostKeyPolicy::Strict;
            Ok(Arc::new(SftpBackend::connect(cfg).await?))
        }
        Protocol::Gcs => {
            let bucket = profile
                .bucket
                .clone()
                .ok_or_else(|| FeryError::InvalidUri {
                    uri: profile.name.clone(),
                    reason: "GCS profile requires `bucket`".into(),
                })?;
            let credential = match &profile.auth {
                AuthRef::KeychainRef { service, account } => {
                    Some(KeychainStore::get_secret(service, account)?)
                }
                AuthRef::EnvVar { var } => std::env::var(var).ok(),
                _ => None,
            };
            let credential_path = std::env::var("GOOGLE_APPLICATION_CREDENTIALS").ok();
            Ok(Arc::new(CloudBackend::gcs(GcsConfig {
                bucket,
                root: profile.root.clone(),
                endpoint: profile.endpoint.clone(),
                credential,
                credential_path,
            })?))
        }
        Protocol::Azblob => {
            let container = profile
                .bucket
                .clone()
                .ok_or_else(|| FeryError::InvalidUri {
                    uri: profile.name.clone(),
                    reason: "Azure Blob profile requires `bucket` (container name)".into(),
                })?;
            let (mut account_name, mut account_key) = (
                std::env::var("AZURE_STORAGE_ACCOUNT").ok(),
                std::env::var("AZURE_STORAGE_KEY").ok(),
            );
            if let AuthRef::KeychainRef { service, account } = &profile.auth {
                let raw = KeychainStore::get_secret(service, account)?;
                if let Some((name, key)) = KeychainStore::parse_key_pair(&raw) {
                    account_name = Some(name);
                    account_key = Some(key);
                }
            }
            Ok(Arc::new(CloudBackend::azblob(AzblobConfig {
                container,
                root: profile.root.clone(),
                endpoint: profile.endpoint.clone().or_else(|| profile.host.clone()),
                account_name,
                account_key,
            })?))
        }
        Protocol::Ftps => {
            let host = profile.host.clone().ok_or_else(|| FeryError::InvalidUri {
                uri: profile.name.clone(),
                reason: "FTPS profile requires `host`".into(),
            })?;
            let username = profile
                .username
                .clone()
                .ok_or_else(|| FeryError::Auth("FTPS profile requires `username`".into()))?;
            let password = match &profile.auth {
                AuthRef::EnvVar { var } => std::env::var(var).map_err(|_| {
                    FeryError::Auth(format!("environment variable '{var}' is not set"))
                })?,
                AuthRef::KeychainRef { service, account } => {
                    KeychainStore::get_secret(service, account)?
                }
                other => {
                    return Err(FeryError::Auth(format!(
                        "FTPS auth mode '{other:?}' needs an env var or keychain reference"
                    )));
                }
            };
            let mut cfg = FtpsConfig::new(host, username, password);
            if let Some(port) = profile.port {
                cfg.port = port;
            }
            if let Some(root) = &profile.root {
                cfg.root = root.clone();
            }
            if let Some(ca) = profile.options.get("ca_cert") {
                cfg.ca_pem_path = Some(PathBuf::from(ca));
            }
            Ok(Arc::new(FtpsBackend::connect(cfg).await?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_bandwidth_limit_accepts_valid_units() {
        assert_eq!(parse_bandwidth_limit("512").unwrap(), 512 * 1024);
        assert_eq!(parse_bandwidth_limit("512B").unwrap(), 512);
        assert_eq!(parse_bandwidth_limit("2m").unwrap(), 2 * 1024 * 1024);
        assert_eq!(parse_bandwidth_limit("2MiB").unwrap(), 2 * 1024 * 1024);
        assert_eq!(parse_bandwidth_limit("1G").unwrap(), 1024 * 1024 * 1024);
    }

    #[test]
    fn parse_bandwidth_limit_rejects_invalid_inputs() {
        for bad in ["", "   ", "0", "0M", "-5M", "10X", "abc", "999999999999G"] {
            assert!(
                parse_bandwidth_limit(bad).is_err(),
                "expected rejection for {bad:?}"
            );
        }
    }
}
