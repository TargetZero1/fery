//! Atomic TOML-backed store for saved `RemoteProfile` entries.

use crate::atomic::write_atomic;
use crate::error::{FeryError, Result};
use crate::model::RemoteProfile;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize, Deserialize)]
struct ProfileFile {
    #[serde(default)]
    profiles: BTreeMap<String, RemoteProfile>,
}

/// Manages reading and writing `profiles.toml` safely.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    path: PathBuf,
}

impl ProfileStore {
    /// Use the default OS configuration directory for Fery.
    pub fn default_location() -> Result<Self> {
        let dirs = ProjectDirs::from("io", "TargetZero1", "Fery").ok_or_else(|| {
            FeryError::Unsupported("unable to resolve OS config directory".to_string())
        })?;
        Ok(Self {
            path: dirs.config_dir().join("profiles.toml"),
        })
    }

    /// Use an explicit file path (ideal for tests or portable configs).
    pub fn at_path(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load_all(&self) -> Result<Vec<RemoteProfile>> {
        let file = self.read_file()?;
        Ok(file.profiles.into_values().collect())
    }

    pub fn get(&self, name: &str) -> Result<RemoteProfile> {
        let file = self.read_file()?;
        file.profiles
            .get(name)
            .cloned()
            .ok_or_else(|| FeryError::ProfileNotFound(name.to_string()))
    }

    pub fn upsert_many(&self, incoming: &[RemoteProfile]) -> Result<usize> {
        let mut file = self.read_file()?;
        let mut count = 0;
        for profile in incoming {
            file.profiles.insert(profile.name.clone(), profile.clone());
            count += 1;
        }
        self.write_file(&file)?;
        Ok(count)
    }

    pub fn remove(&self, name: &str) -> Result<RemoteProfile> {
        let mut file = self.read_file()?;
        let removed = file
            .profiles
            .remove(name)
            .ok_or_else(|| FeryError::ProfileNotFound(name.to_string()))?;
        self.write_file(&file)?;
        Ok(removed)
    }

    fn read_file(&self) -> Result<ProfileFile> {
        if !self.path.exists() {
            return Ok(ProfileFile::default());
        }
        let raw = fs::read_to_string(&self.path).map_err(|e| FeryError::io(&self.path, e))?;
        toml::from_str(&raw).map_err(|e| FeryError::Serialization(e.to_string()))
    }

    fn write_file(&self, file: &ProfileFile) -> Result<()> {
        let rendered =
            toml::to_string_pretty(file).map_err(|e| FeryError::Serialization(e.to_string()))?;
        write_atomic(&self.path, rendered.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AuthRef, Protocol};

    #[test]
    fn store_roundtrips_upsert_get_remove() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = ProfileStore::at_path(dir.path().join("profiles.toml"));
        assert!(store.load_all().expect("empty load").is_empty());

        let mut p = RemoteProfile::new("prod-web", Protocol::Sftp);
        p.host = Some("prod.example.com".to_string());
        p.port = Some(22);
        p.username = Some("deploy".to_string());
        p.auth = AuthRef::SshKeyFile {
            path: PathBuf::from("~/.ssh/id_ed25519"),
        };

        assert_eq!(store.upsert_many(&[p.clone()]).expect("upsert"), 1);
        assert_eq!(store.get("prod-web").expect("get"), p);
        assert_eq!(store.load_all().expect("load").len(), 1);

        store.remove("prod-web").expect("remove");
        assert!(matches!(
            store.get("prod-web"),
            Err(FeryError::ProfileNotFound(_))
        ));
    }
}
