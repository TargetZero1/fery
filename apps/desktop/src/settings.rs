use crate::theme::ThemeMode;
use directories::ProjectDirs;
use fery_core::{FeryError, Result, write_atomic};
use fery_transfer::engine::{MAX_CONCURRENCY, MIN_CONCURRENCY};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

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
        }
    }
}

impl AppSettings {
    pub fn clamped_concurrency(&self) -> usize {
        self.concurrency.clamp(MIN_CONCURRENCY, MAX_CONCURRENCY)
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
        };
        s.save_to(&path).expect("save");
        let loaded = AppSettings::load_from(&path).expect("load");

        assert_eq!(loaded.theme, ThemeMode::Light);
        assert_eq!(loaded.concurrency, MAX_CONCURRENCY);
        assert!(!loaded.verify_blake3);
        assert!(loaded.confirm_delete);
        assert!(loaded.show_hidden);
    }

    #[test]
    fn missing_settings_file_returns_defaults() {
        let dir = tempfile::tempdir().expect("tempdir");
        let loaded = AppSettings::load_from(&dir.path().join("missing.toml")).expect("load");
        assert_eq!(loaded, AppSettings::default());
    }
}
