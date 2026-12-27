//! `fery ls`, `stat`, `mkdir`, `rm`, and `cp` command handlers.

use fery_cloud::{CloudBackend, S3Config, WebdavConfig};
use fery_core::{
    AuthRef, EntryKind, FeryError, FeryUri, KeychainStore, ProfileStore, Protocol, RemoteProfile,
    Result, StorageBackend,
};
use fery_sftp::{HostKeyPolicy, SftpAuth, SftpBackend, SftpConfig};
use fery_transfer::{TransferEngine, TransferOptions};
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

pub async fn cp(src_raw: &str, dst_raw: &str, parallel: usize, verify: bool) -> Result<()> {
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

async fn backend_from_profile(profile: &RemoteProfile) -> Result<Arc<dyn StorageBackend>> {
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
        Protocol::Ftps => Err(FeryError::Unsupported(
            "FTPS backend is planned for Phase 4".into(),
        )),
    }
}
