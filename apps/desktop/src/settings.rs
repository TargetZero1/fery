use crate::theme::ThemeMode;
use directories::ProjectDirs;
use fery_core::{FeryError, Result, write_atomic};
use fery_transfer::engine::{MAX_CONCURRENCY, MIN_CONCURRENCY};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Aggregate bandwidth cap presets shown in Settings (`None` = unlimited).
pub const BANDWIDTH_PRESETS_KBPS: &[(&str, Option<u64>)] = &[
    ("Unlimited", None),
    ("512 KiB/s", Some(512)),
    ("2 MiB/s", Some(2 * 1024)),
    ("10 MiB/s", Some(10 * 1024)),
    ("50 MiB/s", Some(50 * 1024)),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default = "default_concurrency")]
    pub concurrency: usize,
    #[serde(default = "default_true")]
    pub verify_blake3: bool,
    #[serde(default = "default_true")]
    pub confirm_delete: bool,
    #[serde(default)]
    pub show_hidden: bool,
    #[serde(default)]
    pub bandwidth_limit_kbps: Option<u64>,
    #[serde(default = "default_true")]
    pub use_checkpoints: bool,
}

fn default_concurrency() -> usize {
    8
}

fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            concurrency: default_concurrency(),
            verify_blake3: true,
            confirm_delete: true,
            show_hidden: false,
            bandwidth_limit_kbps: None,
            use_checkpoints: true,
        }
    }
}

impl AppSettings {
    pub fn clamped_concurrency(&self) -> usize {
        self.concurrency.clamp(MIN_CONCURRENCY, MAX_CONCURRENCY)
    }

    pub fn bandwidth_limit_bytes_per_sec(&self) -> Option<u64> {
        self.bandwidth_limit_kbps
            .filter(|kbps| *kbps > 0)
            .map(|kbps| kbps.saturating_mul(1024))
    }

    /// Deterministic checkpoint file path for resuming an interrupted transfer between the same
    /// source and destination endpoints.
    pub fn checkpoint_path_for(
        src_label: &str,
        src_path: &str,
        dst_label: &str,
        dst_path: &str,
    ) -> Option<PathBuf> {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for part in [src_label, src_path, dst_label, dst_path] {
            for b in part.as_bytes() {
                hash ^= u64::from(*b);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
            hash ^= 0xff;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        ProjectDirs::from("io", "TargetZero1", "Fery").map(|dirs| {
            dirs.config_dir()
                .join("checkpoints")
                .join(format!("{hash:016x}.json"))
        })
    }

    pub fn default_path() -> Option<PathBuf> {
        ProjectDirs::from("io", "TargetZero1", "Fery")
            .map(|dirs| dirs.config_dir().join("desktop.toml"))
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
        parsed.concurrency = parsed.clamped_concurrency();
        Ok(parsed)
    }

    pub fn save_default(&self) -> Result<()> {
        let path = Self::default_path().ok_or_else(|| {
            FeryError::Unsupported("unable to resolve OS config directory".into())
        })?;
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        let mut clean = self.clone();
        clean.concurrency = clean.clamped_concurrency();
        let rendered =
            toml::to_string_pretty(&clean).map_err(|e| FeryError::Serialization(e.to_string()))?;
        write_atomic(path, rendered.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_clamp_concurrency() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("desktop.toml");

        let s = AppSettings {
            theme: ThemeMode::Light,
            concurrency: 200,
            verify_blake3: false,
            confirm_delete: true,
            show_hidden: true,
            bandwidth_limit_kbps: Some(2048),
            use_checkpoints: false,
        };
        s.save_to(&path).expect("save");
        let loaded = AppSettings::load_from(&path).expect("load");

        assert_eq!(loaded.theme, ThemeMode::Light);
        assert_eq!(loaded.concurrency, MAX_CONCURRENCY);
        assert!(!loaded.verify_blake3);
        assert!(loaded.confirm_delete);
        assert!(loaded.show_hidden);
        assert_eq!(
            loaded.bandwidth_limit_bytes_per_sec(),
            Some(2 * 1024 * 1024)
        );
        assert!(!loaded.use_checkpoints);

        let a = AppSettings::checkpoint_path_for("local", "a/b", "r2", "c");
        let b = AppSettings::checkpoint_path_for("local", "a/b", "r2", "c");
        let c = AppSettings::checkpoint_path_for("local", "a/b", "r2", "d");
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn missing_settings_file_returns_defaults() {
        let dir = tempfile::tempdir().expect("tempdir");
        let loaded = AppSettings::load_from(&dir.path().join("missing.toml")).expect("load");
        assert_eq!(loaded, AppSettings::default());
    }
}
