//! Crash-safe atomic JSON checkpoint store for resumable parallel transfers.

use fery_core::{FeryError, Result, write_atomic};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const CHECKPOINT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletedFile {
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blake3: Option<String>,
}

/// Persisted list of completed destination files for one transfer job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferCheckpoint {
    pub version: u32,
    pub src_root: String,
    pub dst_root: String,
    pub created_epoch_secs: u64,
    #[serde(default)]
    pub completed: BTreeMap<String, CompletedFile>,
}

impl TransferCheckpoint {
    pub fn new(src_root: impl Into<String>, dst_root: impl Into<String>) -> Self {
        let created_epoch_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            version: CHECKPOINT_VERSION,
            src_root: src_root.into(),
            dst_root: dst_root.into(),
            created_epoch_secs,
            completed: BTreeMap::new(),
        }
    }

    /// Load an existing checkpoint, or start a fresh one if the file does not exist yet.
    pub fn load_or_new(path: &Path, src_root: &str, dst_root: &str) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::new(src_root, dst_root));
        }
        let raw = fs::read_to_string(path).map_err(|e| FeryError::io(path, e))?;
        let parsed: Self =
            serde_json::from_str(&raw).map_err(|e| FeryError::Serialization(e.to_string()))?;
        if parsed.version != CHECKPOINT_VERSION
            || parsed.src_root != src_root
            || parsed.dst_root != dst_root
        {
            return Ok(Self::new(src_root, dst_root));
        }
        Ok(parsed)
    }

    /// Persist checkpoint atomically so crashes never leave a truncated JSON file.
    pub fn save(&self, path: &Path) -> Result<()> {
        let bytes =
            serde_json::to_vec_pretty(self).map_err(|e| FeryError::Serialization(e.to_string()))?;
        write_atomic(path, &bytes)
    }

    pub fn is_completed(&self, dst_path: &str, expected_size: u64) -> bool {
        self.completed
            .get(dst_path)
            .is_some_and(|entry| entry.size == expected_size)
    }

    pub fn mark_completed(&mut self, dst_path: String, size: u64, blake3: Option<String>) {
        self.completed
            .insert(dst_path, CompletedFile { size, blake3 });
    }

    pub fn remove_if_exists(path: &Path) -> Result<()> {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(FeryError::io(path, err)),
        }
    }
}
