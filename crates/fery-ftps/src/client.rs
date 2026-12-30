//! Async explicit (`AUTH TLS` + `PROT P`) and opt-in implicit FTPS [`StorageBackend`].

use crate::config::FtpsConfig;
use crate::listing::parse_listing_lines;
use crate::tls::build_tls_config;
use async_trait::async_trait;
use bytes::Bytes;
use fery_core::{Entry, EntryKind, FeryError, Result, StorageBackend};
use std::io::Cursor;
use std::sync::Arc;
use suppaftp::tokio::{AsyncRustlsConnector, AsyncRustlsFtpStream};
use suppaftp::tokio_rustls::TlsConnector;
use suppaftp::types::FileType;
use suppaftp::{FtpError, Mode, Status};
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;
use tokio::sync::Mutex;

/// FTPS client reusing a single authenticated TLS control connection and session cache.
pub struct FtpsBackend {
    config: FtpsConfig,
    stream: Arc<Mutex<AsyncRustlsFtpStream>>,
}

impl FtpsBackend {
    /// Connect using explicit FTPS (`AUTH TLS` + `PROT P`) by default, or legacy implicit TLS
    /// when `config.implicit_tls` is set. Fails immediately if TLS negotiation is rejected.
    pub async fn connect(config: FtpsConfig) -> Result<Self> {
        config.validate()?;
        let tls_config = build_tls_config(config.ca_pem_path.as_deref())?;
        let connector = AsyncRustlsConnector::from(TlsConnector::from(tls_config));

        let addr = format!("{}:{}", config.host.trim(), config.port);
        let tcp = tokio::time::timeout(config.connect_timeout, TcpStream::connect(&addr))
            .await
            .map_err(|_| FeryError::backend("ftps", format!("connection to {addr} timed out")))?
            .map_err(|err| {
                FeryError::backend("ftps", format!("connect to {addr} failed: {err}"))
            })?;

        if config.nodelay {
            let _ = tcp.set_nodelay(true);
        }

        let mut tls_stream = if config.implicit_tls {
            tokio::time::timeout(
                config.connect_timeout,
                AsyncRustlsFtpStream::connect_secure_implicit_with_stream(
                    tcp,
                    connector,
                    config.host.trim(),
                ),
            )
            .await
            .map_err(|_| FeryError::backend("ftps", "implicit TLS handshake timed out"))?
            .map_err(map_ftp_err)?
        } else {
            let plain_stream = tokio::time::timeout(
                config.connect_timeout,
                AsyncRustlsFtpStream::connect_with_stream(tcp),
            )
            .await
            .map_err(|_| FeryError::backend("ftps", "server greeting timed out"))?
            .map_err(map_ftp_err)?;

            tokio::time::timeout(
                config.connect_timeout,
                plain_stream.into_secure(connector, config.host.trim()),
            )
            .await
            .map_err(|_| FeryError::backend("ftps", "AUTH TLS handshake timed out"))?
            .map_err(map_ftp_err)?
        };

        tls_stream
            .login(&config.username, &config.password)
            .await
            .map_err(map_auth_err)?;

        if config.implicit_tls {
            // `connect_secure_implicit_with_stream` does not emit PBSZ/PROT automatically;
            // enforce encrypted data channels explicitly for strict server compatibility.
            tls_stream
                .custom_command("PBSZ 0", &[Status::CommandOk])
                .await
                .map_err(map_ftp_err)?;
            tls_stream
                .custom_command("PROT P", &[Status::CommandOk])
                .await
                .map_err(map_ftp_err)?;
        }

        tls_stream
            .transfer_type(FileType::Binary)
            .await
            .map_err(map_ftp_err)?;
        tls_stream.set_mode(Mode::Passive);

        tracing::debug!(
            host = %config.host,
            port = config.port,
            mode = if config.implicit_tls { "implicit" } else { "explicit" },
            "connected FTPS session"
        );

        Ok(Self {
            config,
            stream: Arc::new(Mutex::new(tls_stream)),
        })
    }

    /// Gracefully send `QUIT` to close the control session.
    pub async fn quit(&self) -> Result<()> {
        let mut guard = self.stream.lock().await;
        guard.quit().await.map_err(map_ftp_err)
    }

    async fn list_dir(
        &self,
        stream: &mut AsyncRustlsFtpStream,
        target: &str,
    ) -> Result<Vec<Entry>> {
        let arg = if target.is_empty() {
            None
        } else {
            Some(target)
        };

        match stream.mlsd(arg).await {
            Ok(lines) => Ok(parse_listing_lines(target, &lines, true)),
            Err(FtpError::UnexpectedResponse(resp))
                if matches!(
                    resp.status,
                    Status::BadCommand
                        | Status::CommandNotImplemented
                        | Status::NotImplemented
                        | Status::NotImplementedParameter
                        | Status::BadSequence
                ) =>
            {
                let lines = stream.list(arg).await.map_err(map_ftp_err)?;
                Ok(parse_listing_lines(target, &lines, false))
            }
            Err(err) => Err(map_ftp_err(err)),
        }
    }
}

#[async_trait]
impl StorageBackend for FtpsBackend {
    fn backend_name(&self) -> &str {
        "ftps"
    }

    async fn list(&self, path: &str) -> Result<Vec<Entry>> {
        let target = self.config.resolve_path(path);
        let mut stream = self.stream.lock().await;
        self.list_dir(&mut stream, &target).await
    }

    async fn stat(&self, path: &str) -> Result<Entry> {
        let target = self.config.resolve_path(path);
        if target.is_empty() || target == "/" || target == "." {
            return Ok(Entry {
                path: target,
                name: "/".to_string(),
                kind: EntryKind::Dir,
                size: 0,
                modified_epoch_secs: None,
                etag: None,
            });
        }

        let mut stream = self.stream.lock().await;
        let (parent, name) = FtpsConfig::split_parent_and_name(&target);
        if let Ok(entries) = self.list_dir(&mut stream, &parent).await
            && let Some(found) = entries.into_iter().find(|e| e.name == name)
        {
            return Ok(found);
        }

        match stream.size(&target).await {
            Ok(size) => {
                let modified_epoch_secs = stream
                    .mdtm(&target)
                    .await
                    .ok()
                    .and_then(|dt| dt.date().year().checked_sub(1970).map(|_| dt))
                    .and_then(|dt| {
                        jiff_to_epoch(
                            dt.year(),
                            dt.month(),
                            dt.day(),
                            dt.hour(),
                            dt.minute(),
                            dt.second(),
                        )
                    });
                Ok(Entry {
                    path: target,
                    name,
                    kind: EntryKind::File,
                    size: size as u64,
                    modified_epoch_secs,
                    etag: None,
                })
            }
            Err(FtpError::UnexpectedResponse(resp)) if resp.status == Status::FileUnavailable => {
                Err(FeryError::backend("ftps", format!("not found: {target}")))
            }
            Err(err) => Err(map_ftp_err(err)),
        }
    }

    async fn read_bytes(&self, path: &str) -> Result<Bytes> {
        let target = self.config.resolve_path(path);
        let mut stream = self.stream.lock().await;
        let mut data = stream.retr_as_stream(&target).await.map_err(map_ftp_err)?;
        let mut buf = Vec::new();
        data.read_to_end(&mut buf)
            .await
            .map_err(|err| FeryError::backend("ftps", format!("read failed: {err}")))?;
        data.finish().await.map_err(map_ftp_err)?;
        Ok(Bytes::from(buf))
    }

    async fn write_bytes(&self, path: &str, data: Bytes) -> Result<()> {
        let target = self.config.resolve_path(path);
        let mut stream = self.stream.lock().await;
        let mut cursor = Cursor::new(data.as_ref());
        stream
            .put_file(&target, &mut cursor)
            .await
            .map_err(map_ftp_err)?;
        Ok(())
    }

    async fn mkdir(&self, path: &str) -> Result<()> {
        let target = self.config.resolve_path(path);
        if target.is_empty() || target == "/" || target == "." {
            return Ok(());
        }
        let mut stream = self.stream.lock().await;
        match stream.mkdir(&target).await {
            Ok(()) => Ok(()),
            Err(FtpError::UnexpectedResponse(resp)) if resp.status == Status::FileUnavailable => {
                // Create intermediate directories best-effort when missing.
                let is_abs = target.starts_with('/');
                let mut cur = String::new();
                for seg in target.split('/').filter(|s| !s.is_empty()) {
                    if !cur.is_empty() || is_abs {
                        cur.push('/');
                    }
                    cur.push_str(seg);
                    if let Err(err) = stream.mkdir(&cur).await {
                        tracing::trace!(dir = %cur, %err, "mkdir intermediate skipped");
                    }
                }
                Ok(())
            }
            Err(err) => Err(map_ftp_err(err)),
        }
    }

    async fn delete(&self, path: &str) -> Result<()> {
        let target = self.config.resolve_path(path);
        let mut stream = self.stream.lock().await;
        match stream.rm(&target).await {
            Ok(()) => Ok(()),
            Err(file_err) => match stream.rmdir(&target).await {
                Ok(()) => Ok(()),
                Err(_) => Err(map_ftp_err(file_err)),
            },
        }
    }
}

fn map_auth_err(err: FtpError) -> FeryError {
    FeryError::Auth(format!("FTPS authentication failed: {err}"))
}

fn map_ftp_err(err: FtpError) -> FeryError {
    match err {
        FtpError::UnexpectedResponse(ref resp) if resp.status == Status::FileUnavailable => {
            FeryError::backend(
                "ftps",
                format!("not found: {}", String::from_utf8_lossy(&resp.body).trim()),
            )
        }
        other => FeryError::backend("ftps", other.to_string()),
    }
}

fn jiff_to_epoch(year: i16, month: i8, day: i8, hour: i8, min: i8, sec: i8) -> Option<i64> {
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let y = i64::from(year);
    let m = i64::from(month);
    let d = i64::from(day);
    // Howard Hinnant's civil-from-days inverse (UTC, zero external deps).
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = y_adj.div_euclid(400);
    let yoe = y_adj.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + i64::from(hour) * 3_600 + i64::from(min) * 60 + i64::from(sec))
}
