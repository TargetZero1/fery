//! Async `StorageBackend` implementation over `russh` + `russh-sftp`.

use crate::config::{HostKeyPolicy, SftpAuth, SftpConfig};
use async_trait::async_trait;
use bytes::Bytes;
use fery_core::{Entry, EntryKind, FeryError, Result, StorageBackend};
use russh::ChannelMsg;
use russh::client::{self, Handle};
use russh::keys::{self, HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{FileAttributes, OpenFlags};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::warn;

struct ClientHandler {
    policy: HostKeyPolicy,
}

impl client::Handler for ClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, Self::Error> {
        let fingerprint = server_public_key
            .public_key()
            .fingerprint(HashAlg::Sha256)
            .to_string();
        match &self.policy {
            HostKeyPolicy::AcceptNew => {
                warn!(%fingerprint, "accepting SSH host key under AcceptNew policy");
                Ok(true)
            }
            HostKeyPolicy::PinnedSha256(expected) => Ok(fingerprint == *expected),
            HostKeyPolicy::Strict => {
                warn!(%fingerprint, "rejecting unverified SSH host key under Strict policy");
                Ok(false)
            }
        }
    }
}

/// Pure-Rust SFTP storage backend maintaining an active SSH session + SFTP channel.
pub struct SftpBackend {
    cfg: SftpConfig,
    // Keep handle alive for the lifetime of the SFTP subsystem channel.
    _ssh: Handle<ClientHandler>,
    sftp: Arc<SftpSession>,
}

impl SftpBackend {
    /// Connect, verify the host key per `cfg.host_key_policy`, authenticate, and open SFTP.
    pub async fn connect(cfg: SftpConfig) -> Result<Self> {
        cfg.validate()?;

        let ssh_cfg = Arc::new(client::Config {
            nodelay: cfg.nodelay,
            keepalive_interval: cfg.keepalive_interval,
            ..Default::default()
        });

        let handler = ClientHandler {
            policy: cfg.host_key_policy.clone(),
        };
        let addr = (cfg.host.as_str(), cfg.port);
        let mut handle = client::connect(ssh_cfg, addr, handler)
            .await
            .map_err(|e| FeryError::backend("sftp", format!("SSH connect failed: {e}")))?;

        let authenticated = match &cfg.auth {
            SftpAuth::Password(password) => handle
                .authenticate_password(&cfg.username, password)
                .await
                .map_err(|e| FeryError::Auth(format!("password auth failed: {e}")))?,
            SftpAuth::KeyFile { path, passphrase } => {
                let key = keys::load_secret_key(path, passphrase.as_deref()).map_err(|e| {
                    FeryError::Auth(format!("failed to load key '{}': {e}", path.display()))
                })?;
                let hash_alg = handle
                    .best_supported_rsa_hash()
                    .await
                    .map_err(|e| FeryError::Auth(e.to_string()))?
                    .flatten();
                let key_with_alg = PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg);
                handle
                    .authenticate_publickey(&cfg.username, key_with_alg)
                    .await
                    .map_err(|e| FeryError::Auth(format!("publickey auth failed: {e}")))?
            }
        };

        if !authenticated.success() {
            return Err(FeryError::Auth(format!(
                "SSH authentication rejected for '{}@{}'",
                cfg.username, cfg.host
            )));
        }

        let channel = handle
            .channel_open_session()
            .await
            .map_err(|e| FeryError::backend("sftp", format!("open session failed: {e}")))?;
        channel
            .request_subsystem(true, "sftp")
            .await
            .map_err(|e| FeryError::backend("sftp", format!("SFTP subsystem failed: {e}")))?;

        let sftp = SftpSession::new(channel.into_stream())
            .await
            .map_err(|e| FeryError::backend("sftp", format!("SFTP init failed: {e}")))?;

        Ok(Self {
            cfg,
            _ssh: handle,
            sftp: Arc::new(sftp),
        })
    }

    /// Run a command over a new SSH session channel reusing the live connection.
    pub async fn exec_command_raw(&self, cmd: &str) -> Result<(Option<u32>, String, String, bool)> {
        const MAX_OUTPUT_BYTES: usize = 128 * 1024;
        let mut channel =
            self._ssh.channel_open_session().await.map_err(|e| {
                FeryError::backend("sftp", format!("open exec channel failed: {e}"))
            })?;
        channel
            .exec(true, cmd)
            .await
            .map_err(|e| FeryError::backend("sftp", format!("exec failed: {e}")))?;

        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let mut truncated = false;
        let mut exit_code = None;

        while let Some(msg) = channel.wait().await {
            match msg {
                ChannelMsg::Data { data } => {
                    if stdout.len() < MAX_OUTPUT_BYTES {
                        let remain = MAX_OUTPUT_BYTES - stdout.len();
                        let take = data.len().min(remain);
                        stdout.extend_from_slice(&data[..take]);
                        if take < data.len() {
                            truncated = true;
                        }
                    } else {
                        truncated = true;
                    }
                }
                ChannelMsg::ExtendedData { data, ext: 1 } => {
                    if stderr.len() < MAX_OUTPUT_BYTES {
                        let remain = MAX_OUTPUT_BYTES - stderr.len();
                        let take = data.len().min(remain);
                        stderr.extend_from_slice(&data[..take]);
                        if take < data.len() {
                            truncated = true;
                        }
                    } else {
                        truncated = true;
                    }
                }
                ChannelMsg::ExitStatus { exit_status } => exit_code = Some(exit_status),
                ChannelMsg::Close => break,
                _ => {}
            }
        }

        Ok((
            exit_code,
            String::from_utf8_lossy(&stdout).into_owned(),
            String::from_utf8_lossy(&stderr).into_owned(),
            truncated,
        ))
    }

    /// Best-effort metadata update; treats unsupported `SETSTAT` (e.g., S3 gateways) as non-fatal.
    pub async fn try_set_mtime(&self, path: &str, mtime: u32) {
        let remote = self.cfg.resolve_path(path);
        let attrs = FileAttributes {
            mtime: Some(mtime),
            ..Default::default()
        };
        if let Err(err) = self.sftp.set_metadata(&remote, attrs).await {
            warn!(path = %remote, %err, "ignoring unsupported SFTP SETSTAT/mtime update");
        }
    }

    fn meta_to_entry(path: String, name: String, meta: &FileAttributes) -> Entry {
        let kind = if meta.is_dir() {
            EntryKind::Dir
        } else if meta.is_regular() {
            EntryKind::File
        } else {
            EntryKind::Other
        };
        Entry {
            path,
            name,
            kind,
            size: meta.size.unwrap_or(0),
            modified_epoch_secs: meta.mtime.map(i64::from),
            etag: None,
        }
    }
}

#[async_trait]
impl StorageBackend for SftpBackend {
    fn backend_name(&self) -> &str {
        "sftp"
    }

    async fn list(&self, path: &str) -> Result<Vec<Entry>> {
        let remote = self.cfg.resolve_path(path);
        let dir = self
            .sftp
            .read_dir(&remote)
            .await
            .map_err(|e| FeryError::backend("sftp", e.to_string()))?;

        let base = path.trim().trim_matches('/');
        let mut entries = Vec::new();
        for item in dir {
            let name = item.file_name();
            if name == "." || name == ".." {
                continue;
            }
            let full_path = if base.is_empty() {
                name.clone()
            } else {
                format!("{base}/{name}")
            };
            entries.push(Self::meta_to_entry(full_path, name, &item.metadata()));
        }
        Ok(entries)
    }

    async fn stat(&self, path: &str) -> Result<Entry> {
        let remote = self.cfg.resolve_path(path);
        let meta = self
            .sftp
            .metadata(&remote)
            .await
            .map_err(|e| FeryError::backend("sftp", e.to_string()))?;
        let trimmed = path.trim().trim_matches('/');
        let name = trimmed.rsplit('/').next().unwrap_or(trimmed).to_string();
        Ok(Self::meta_to_entry(trimmed.to_string(), name, &meta))
    }

    async fn read_bytes(&self, path: &str) -> Result<Bytes> {
        let remote = self.cfg.resolve_path(path);
        let mut file = self
            .sftp
            .open(&remote)
            .await
            .map_err(|e| FeryError::backend("sftp", e.to_string()))?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)
            .await
            .map_err(|e| FeryError::backend("sftp", e.to_string()))?;
        Ok(Bytes::from(buf))
    }

    async fn write_bytes(&self, path: &str, data: Bytes) -> Result<()> {
        let remote = self.cfg.resolve_path(path);
        let flags = OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE;
        let mut file = self
            .sftp
            .open_with_flags(&remote, flags)
            .await
            .map_err(|e| FeryError::backend("sftp", e.to_string()))?;
        file.write_all(&data)
            .await
            .map_err(|e| FeryError::backend("sftp", e.to_string()))?;
        file.shutdown()
            .await
            .map_err(|e| FeryError::backend("sftp", e.to_string()))?;
        Ok(())
    }

    async fn mkdir(&self, path: &str) -> Result<()> {
        let remote = self.cfg.resolve_path(path);
        self.sftp
            .create_dir(&remote)
            .await
            .map_err(|e| FeryError::backend("sftp", e.to_string()))?;
        Ok(())
    }

    async fn delete(&self, path: &str) -> Result<()> {
        let remote = self.cfg.resolve_path(path);
        self.sftp
            .remove_file(&remote)
            .await
            .map_err(|e| FeryError::backend("sftp", e.to_string()))?;
        Ok(())
    }

    async fn exec_command(&self, cmd: &str) -> Result<String> {
        let (code, stdout, stderr, truncated) = self.exec_command_raw(cmd).await?;
        let mut out = String::new();
        if !stdout.is_empty() {
            out.push_str(&stdout);
        }
        if !stderr.is_empty() {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("[stderr]\n");
            out.push_str(&stderr);
        }
        if truncated {
            out.push_str("\n... (output truncated at 128 KiB)");
        }
        if let Some(c) = code
            && c != 0
        {
            out.push_str(&format!("\n[exit {c}]"));
        }
        Ok(out)
    }
}
