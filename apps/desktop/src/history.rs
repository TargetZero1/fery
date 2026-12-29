//! Persistent TOML transfer history stored atomically beside `desktop.toml`.

use crate::state::JobStatus;
use directories::ProjectDirs;
use fery_core::{FeryError, Result, write_atomic};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_HISTORY_ENTRIES: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HistoryStatus {
    Done,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub timestamp_epoch_secs: i64,
    pub label: String,
    pub status: HistoryStatus,
    pub files_transferred: u64,
    pub bytes_transferred: u64,
    pub rate_mib_s: f64,
    pub verified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransferHistory {
    #[serde(default)]
    pub entries: Vec<HistoryEntry>,
}

impl TransferHistory {
    pub fn default_path() -> Option<PathBuf> {
        ProjectDirs::from("io", "TargetZero1", "Fery")
            .map(|dirs| dirs.config_dir().join("history.toml"))
    }

    pub fn load_default() -> Self {
        Self::default_path()
            .and_then(|p| Self::load_from(&p).ok())
            .unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path).map_err(|e| FeryError::io(path, e))?;
        let mut parsed: Self =
            toml::from_str(&raw).map_err(|e| FeryError::Serialization(e.to_string()))?;
        if parsed.entries.len() > MAX_HISTORY_ENTRIES {
            let drain = parsed.entries.len() - MAX_HISTORY_ENTRIES;
            parsed.entries.drain(0..drain);
        }
        Ok(parsed)
    }

    pub fn save_default(&self) -> Result<()> {
        let path = Self::default_path().ok_or_else(|| {
            FeryError::Unsupported("unable to resolve OS config directory".into())
        })?;
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        let rendered =
            toml::to_string_pretty(self).map_err(|e| FeryError::Serialization(e.to_string()))?;
        write_atomic(path, rendered.as_bytes())
    }

    pub fn record_outcome(
        &mut self,
        label: String,
        status: &JobStatus,
        files_transferred: u64,
        bytes_transferred: u64,
        rate_mib_s: f64,
        verified: bool,
    ) {
        let (hist_status, error) = match status {
            JobStatus::Done => (HistoryStatus::Done, None),
            JobStatus::Cancelled => (HistoryStatus::Cancelled, None),
            JobStatus::Failed(msg) => (HistoryStatus::Failed, Some(msg.clone())),
            JobStatus::Running | JobStatus::Paused => return,
        };
        let timestamp_epoch_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.entries.push(HistoryEntry {
            timestamp_epoch_secs,
            label,
            status: hist_status,
            files_transferred,
            bytes_transferred,
            rate_mib_s,
            verified,
            error,
        });
        if self.entries.len() > MAX_HISTORY_ENTRIES {
            let drain = self.entries.len() - MAX_HISTORY_ENTRIES;
            self.entries.drain(0..drain);
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_roundtrips_and_caps_at_max_entries() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("history.toml");

        let mut hist = TransferHistory::default();
        for i in 0..(MAX_HISTORY_ENTRIES + 5) {
            hist.record_outcome(format!("file-{i}"), &JobStatus::Done, 1, 1024, 12.5, true);
        }
        assert_eq!(hist.entries.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(hist.entries[0].label, "file-5");

        hist.record_outcome(
            "bad.bin".into(),
            &JobStatus::Failed("timeout".into()),
            0,
            0,
            0.0,
            false,
        );
        assert_eq!(hist.entries.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(
            hist.entries.last().unwrap().error.as_deref(),
            Some("timeout")
        );

        hist.save_to(&path).expect("save");
        let loaded = TransferHistory::load_from(&path).expect("load");
        assert_eq!(loaded.entries.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(loaded.entries.last().unwrap().label, "bad.bin");

        hist.clear();
        hist.save_to(&path).expect("save cleared");
        let cleared = TransferHistory::load_from(&path).expect("load cleared");
        assert!(cleared.entries.is_empty());
    }

    #[test]
    fn missing_history_file_returns_empty() {
        let dir = tempfile::tempdir().expect("tempdir");
        let loaded = TransferHistory::load_from(&dir.path().join("missing.toml")).expect("load");
        assert!(loaded.entries.is_empty());
    }
}
