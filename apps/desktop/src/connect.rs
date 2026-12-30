use fery_cloud::{AzblobConfig, CloudBackend, GcsConfig, S3Config, WebdavConfig};
use fery_core::{
    AuthRef, FeryError, KeychainStore, Protocol, RemoteProfile, Result, StorageBackend,
};
use fery_ftps::{FtpsBackend, FtpsConfig};
use fery_import::{ImportResult, import_aws_files, import_filezilla_file, import_ssh_file};
use fery_sftp::{HostKeyPolicy, SftpAuth, SftpBackend, SftpConfig};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneSource {
    Local(PathBuf),
    Profile(Box<RemoteProfile>),
    LabeledLocal {
        label: String,
        badge: &'static str,
        root: PathBuf,
    },
}

impl PaneSource {
    pub fn display_label(&self) -> String {
        match self {
            Self::Local(root) => root
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| root.display().to_string()),
            Self::Profile(p) => p.name.clone(),
            Self::LabeledLocal { label, .. } => label.clone(),
        }
    }

    pub fn protocol_badge(&self) -> &'static str {
        match self {
            Self::Local(_) => "LOCAL",
            Self::LabeledLocal { badge, .. } => badge,
            Self::Profile(p) => match p.protocol {
                Protocol::Local => "LOCAL",
                Protocol::Sftp => "SFTP",
                Protocol::S3 => "S3",
                Protocol::R2 => "R2",
                Protocol::B2 => "B2",
                Protocol::Minio => "MINIO",
                Protocol::Gcs => "GCS",
                Protocol::Azblob => "AZBLOB",
                Protocol::Webdav => "DAV",
                Protocol::Ftps => "FTPS",
            },
        }
    }
}

pub fn default_local_root() -> PathBuf {
    directories::UserDirs::new()
        .map(|d| d.home_dir().to_path_buf())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

pub async fn open_pane_backend(source: &PaneSource) -> Result<Arc<dyn StorageBackend>> {
    match source {
        PaneSource::Local(root) | PaneSource::LabeledLocal { root, .. } => {
            Ok(Arc::new(CloudBackend::local(root)?))
        }
        PaneSource::Profile(profile) => backend_from_profile(profile).await,
    }
}

pub async fn test_profile_connection(
    profile: &RemoteProfile,
    secret_override: Option<&str>,
) -> Result<usize> {
    let backend = match secret_override {
        Some(secret) => backend_with_inline_secret(profile, secret).await?,
        None => backend_from_profile(profile).await?,
    };
    let entries = tokio::time::timeout(std::time::Duration::from_secs(10), backend.list(""))
        .await
        .map_err(|_| {
            FeryError::backend(profile.protocol.as_str(), "connection timed out (10s)")
        })??;
    Ok(entries.len())
}

async fn backend_with_inline_secret(
    profile: &RemoteProfile,
    secret: &str,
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
                    reason: "object storage profile requires bucket".into(),
                })?;
            let (ak, sk) = KeychainStore::parse_key_pair(secret).ok_or_else(|| {
                FeryError::Auth(
                    "S3 keychain secret must be formatted as ACCESS_KEY:SECRET_KEY".into(),
                )
            })?;
            Ok(Arc::new(CloudBackend::s3(
                profile.protocol.as_str(),
                S3Config {
                    bucket,
                    region: profile.region.clone(),
                    endpoint: profile.endpoint.clone(),
                    root: profile.root.clone(),
                    access_key_id: Some(ak),
                    secret_access_key: Some(sk),
                },
            )?))
        }
        Protocol::Webdav => {
            let endpoint = profile
                .endpoint
                .clone()
                .or_else(|| profile.host.clone())
                .ok_or_else(|| FeryError::InvalidUri {
                    uri: profile.name.clone(),
                    reason: "webdav profile requires endpoint or host".into(),
                })?;
            Ok(Arc::new(CloudBackend::webdav(WebdavConfig {
                endpoint,
                root: profile.root.clone(),
                username: profile.username.clone(),
                password: Some(secret.to_string()),
            })?))
        }
        Protocol::Sftp => {
            let host = profile.host.clone().ok_or_else(|| FeryError::InvalidUri {
                uri: profile.name.clone(),
                reason: "SFTP profile requires host".into(),
            })?;
            let username = profile
                .username
                .clone()
                .ok_or_else(|| FeryError::Auth("SFTP profile requires username".into()))?;
            let mut cfg = SftpConfig::new(host, username, SftpAuth::Password(secret.to_string()));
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
                    reason: "GCS profile requires bucket".into(),
                })?;
            Ok(Arc::new(CloudBackend::gcs(GcsConfig {
                bucket,
                root: profile.root.clone(),
                endpoint: profile.endpoint.clone(),
                credential: Some(secret.to_string()),
                credential_path: None,
            })?))
        }
        Protocol::Azblob => {
            let container = profile
                .bucket
                .clone()
                .ok_or_else(|| FeryError::InvalidUri {
                    uri: profile.name.clone(),
                    reason: "Azure Blob profile requires bucket (container name)".into(),
                })?;
            let (name, key) = KeychainStore::parse_key_pair(secret).ok_or_else(|| {
                FeryError::Auth(
                    "Azure Blob secret must be formatted as ACCOUNT_NAME:ACCOUNT_KEY".into(),
                )
            })?;
            Ok(Arc::new(CloudBackend::azblob(AzblobConfig {
                container,
                root: profile.root.clone(),
                endpoint: profile.endpoint.clone().or_else(|| profile.host.clone()),
                account_name: Some(name),
                account_key: Some(key),
            })?))
        }
        Protocol::Ftps => connect_ftps(profile, secret.to_string()).await,
    }
}

async fn connect_ftps(
    profile: &RemoteProfile,
    password: String,
) -> Result<Arc<dyn StorageBackend>> {
    let host = profile.host.clone().ok_or_else(|| FeryError::InvalidUri {
        uri: profile.name.clone(),
        reason: "FTPS profile requires host".into(),
    })?;
    let username = profile
        .username
        .clone()
        .ok_or_else(|| FeryError::Auth("FTPS profile requires username".into()))?;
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
    if let Some(flag) = profile.options.get("implicit_tls") {
        cfg.implicit_tls = FtpsConfig::parse_bool_flag(flag);
    }
    Ok(Arc::new(FtpsBackend::connect(cfg).await?))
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
                    reason: "object storage profile requires bucket".into(),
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
                    reason: "webdav profile requires endpoint or host".into(),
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
                reason: "SFTP profile requires host".into(),
            })?;
            let username = profile
                .username
                .clone()
                .ok_or_else(|| FeryError::Auth("SFTP profile requires username".into()))?;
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
                        "SFTP auth '{other:?}' needs a key file or env var reference"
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
                    reason: "GCS profile requires bucket".into(),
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
                    reason: "Azure Blob profile requires bucket (container name)".into(),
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
            let password = match &profile.auth {
                AuthRef::EnvVar { var } => std::env::var(var).map_err(|_| {
                    FeryError::Auth(format!("environment variable '{var}' is not set"))
                })?,
                AuthRef::KeychainRef { service, account } => {
                    KeychainStore::get_secret(service, account)?
                }
                other => {
                    return Err(FeryError::Auth(format!(
                        "FTPS auth '{other:?}' needs an env var or keychain reference"
                    )));
                }
            };
            connect_ftps(profile, password).await
        }
    }
}

pub fn scan_local_configs() -> ImportResult {
    let mut combined = ImportResult::default();
    let home = directories::UserDirs::new().map(|d| d.home_dir().to_path_buf());

    if let Some(home) = &home {
        let ssh_cfg = home.join(".ssh").join("config");
        if ssh_cfg.exists() {
            match import_ssh_file(&ssh_cfg) {
                Ok(res) => combined.merge(res),
                Err(e) => combined.warnings.push(format!("SSH config: {e}")),
            }
        }

        let aws_cfg = home.join(".aws").join("config");
        let aws_creds = home.join(".aws").join("credentials");
        if aws_cfg.exists() || aws_creds.exists() {
            let creds_opt = aws_creds.exists().then_some(aws_creds.as_path());
            match import_aws_files(&aws_cfg, creds_opt) {
                Ok(res) => combined.merge(res),
                Err(e) => combined.warnings.push(format!("AWS config: {e}")),
            }
        }
    }

    let mut fz_candidates = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        fz_candidates.push(
            PathBuf::from(appdata)
                .join("FileZilla")
                .join("sitemanager.xml"),
        );
    }
    if let Some(home) = &home {
        fz_candidates.push(
            home.join(".config")
                .join("filezilla")
                .join("sitemanager.xml"),
        );
        fz_candidates.push(home.join(".filezilla").join("sitemanager.xml"));
    }

    for path in fz_candidates {
        if path.exists() {
            match import_filezilla_file(&path) {
                Ok(res) => combined.merge(res),
                Err(e) => combined.warnings.push(format!("FileZilla XML: {e}")),
            }
            break;
        }
    }

    combined
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_connection_local_returns_entry_count() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("a.txt"), b"a").expect("write a");
        std::fs::write(dir.path().join("b.txt"), b"b").expect("write b");

        let mut profile = RemoteProfile::new("local-test", Protocol::Local);
        profile.root = Some(dir.path().to_string_lossy().into_owned());
        let count = test_profile_connection(&profile, None)
            .await
            .expect("local test connection");
        assert_eq!(count, 2);

        let ftps = RemoteProfile::new("ftps-test", Protocol::Ftps);
        assert!(test_profile_connection(&ftps, None).await.is_err());
    }
}
