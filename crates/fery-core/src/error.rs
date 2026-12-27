//! Shared error types for all Fery crates.

use std::path::PathBuf;
use thiserror::Error;

/// Unified result alias used across Fery crates.
pub type Result<T> = std::result::Result<T, FeryError>;

/// Structured error categories returned by Fery engines and tools.
#[derive(Debug, Error)]
pub enum FeryError {
    #[error("invalid URI '{uri}': {reason}")]
    InvalidUri { uri: String, reason: String },

    #[error("unsafe path rejected '{path}': {reason}")]
    PathTraversal { path: String, reason: String },

    #[error("profile not found: '{0}'")]
    ProfileNotFound(String),

    #[error("I/O error at '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("authentication error: {0}")]
    Auth(String),

    #[error("backend error ({backend}): {message}")]
    Backend { backend: String, message: String },

    #[error("unsupported operation: {0}")]
    Unsupported(String),

    #[error("serialization error: {0}")]
    Serialization(String),

    #[error("integrity mismatch on '{path}': expected {expected}, got {actual}")]
    IntegrityMismatch {
        path: String,
        expected: String,
        actual: String,
    },

    #[error("transfer cancelled")]
    Cancelled,
}

impl FeryError {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    pub fn backend(backend: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Backend {
            backend: backend.into(),
            message: message.into(),
        }
    }
}
