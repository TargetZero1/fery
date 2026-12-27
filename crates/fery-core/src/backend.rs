//! Protocol-agnostic async storage backend trait.

use crate::error::Result;
use crate::model::Entry;
use async_trait::async_trait;
use bytes::Bytes;

/// Unified async interface implemented by OpenDAL cloud backends and `russh` SFTP.
#[async_trait]
pub trait StorageBackend: Send + Sync {
    /// Human-readable backend identifier (e.g., `"local"`, `"s3"`, `"r2"`, `"sftp"`).
    fn backend_name(&self) -> &str;

    /// List direct children of `path`. Use `""` or `"/"` for the backend root.
    async fn list(&self, path: &str) -> Result<Vec<Entry>>;

    /// Fetch metadata for a single file or directory.
    async fn stat(&self, path: &str) -> Result<Entry>;

    /// Read the full contents of a file into memory.
    async fn read_bytes(&self, path: &str) -> Result<Bytes>;

    /// Write `data` to `path`, replacing any existing file.
    async fn write_bytes(&self, path: &str, data: Bytes) -> Result<()>;

    /// Create a directory (and missing parents where supported).
    async fn mkdir(&self, path: &str) -> Result<()>;

    /// Remove a file or empty directory.
    async fn delete(&self, path: &str) -> Result<()>;

    /// Run a shell command on backends that expose an SSH session.
    async fn exec_command(&self, _cmd: &str) -> Result<String> {
        Err(crate::error::FeryError::Unsupported(format!(
            "remote command execution is not supported on '{}'",
            self.backend_name()
        )))
    }
}
