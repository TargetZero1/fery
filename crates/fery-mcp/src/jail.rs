//! Segment-aware path jailing with symlink and dangling-symlink escape checks.

use std::fs;
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

/// Errors returned when a path violates the configured MCP jail.
#[derive(Debug, Error)]
pub enum JailError {
    #[error("path rejected '{path}': {reason}")]
    Rejected { path: String, reason: String },

    #[error("jail root error at '{path}': {source}")]
    RootIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("symlink check failed at '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

impl JailError {
    fn reject(path: &str, reason: impl Into<String>) -> Self {
        Self::Rejected {
            path: path.to_string(),
            reason: reason.into(),
        }
    }
}

/// Validates and normalizes MCP tool paths inside an optional local root and prefix.
#[derive(Debug, Clone)]
pub struct PathJail {
    local_root: Option<PathBuf>,
    prefix_segments: Vec<String>,
}

impl PathJail {
    /// Create a jail for remote backends restricted to an optional relative prefix.
    pub fn remote(prefix: Option<&str>) -> Result<Self, JailError> {
        let prefix_segments = parse_optional_prefix(prefix)?;
        Ok(Self {
            local_root: None,
            prefix_segments,
        })
    }

    /// Create a jail backed by a local filesystem root and optional relative prefix.
    ///
    /// Canonicalizes `root` immediately and verifies that any `prefix` stays inside it.
    pub fn local(root: impl AsRef<Path>, prefix: Option<&str>) -> Result<Self, JailError> {
        let root_ref = root.as_ref();
        let canonical_root = fs::canonicalize(root_ref).map_err(|source| JailError::RootIo {
            path: root_ref.to_path_buf(),
            source,
        })?;
        let prefix_segments = parse_optional_prefix(prefix)?;
        let jail = Self {
            local_root: Some(canonical_root),
            prefix_segments,
        };
        if !jail.prefix_segments.is_empty() {
            let prefix_raw = jail.prefix_segments.join("/");
            jail.verify_local_existing(&prefix_raw, &jail.prefix_segments)?;
        }
        Ok(jail)
    }

    /// Canonical local jail root, if this jail targets a local filesystem backend.
    pub fn local_root(&self) -> Option<&Path> {
        self.local_root.as_deref()
    }

    /// Active prefix segments enforced at segment boundaries.
    pub fn prefix_segments(&self) -> &[String] {
        &self.prefix_segments
    }

    /// Validate a path for read/list/stat operations.
    ///
    /// Returns a normalized POSIX relative key (without a leading `/`) suitable for
    /// `StorageBackend`. When `allow_root` is true, `""` and `"/"` map to the active
    /// jail root (or configured prefix).
    pub fn resolve_existing(&self, raw: &str, allow_root: bool) -> Result<String, JailError> {
        let rel = parse_input_segments(raw, allow_root)?;
        let full = self.apply_prefix(&rel, raw)?;

        if self.local_root.is_some() {
            self.verify_local_existing(raw, &full)?;
        }

        Ok(full.join("/"))
    }

    /// Validate a destination path for write/create operations.
    ///
    /// Always rejects the empty root path and checks all existing ancestors on local
    /// backends so escaping or dangling symlinks cannot redirect writes outside the jail.
    pub fn resolve_for_write(&self, raw: &str) -> Result<String, JailError> {
        let rel = parse_input_segments(raw, false)?;
        let full = self.apply_prefix(&rel, raw)?;
        if full.is_empty() {
            return Err(JailError::reject(raw, "write target cannot be jail root"));
        }

        if let Some(root) = &self.local_root {
            verify_local_ancestors(root, raw, &full)?;
        }

        Ok(full.join("/"))
    }

    /// Check whether a backend-returned key stays within the active prefix at a segment boundary.
    pub fn contains_key(&self, key: &str) -> bool {
        let Ok(segments) = parse_input_segments(key.trim_matches('/'), true) else {
            return false;
        };
        if segments.len() < self.prefix_segments.len() {
            return false;
        }
        segments
            .iter()
            .zip(self.prefix_segments.iter())
            .all(|(actual, expected)| actual == expected)
    }

    fn apply_prefix(&self, rel: &[String], raw: &str) -> Result<Vec<String>, JailError> {
        if self.prefix_segments.is_empty() {
            return Ok(rel.to_vec());
        }
        let mut combined = Vec::with_capacity(self.prefix_segments.len() + rel.len());
        combined.extend(self.prefix_segments.iter().cloned());
        combined.extend(rel.iter().cloned());
        if !combined
            .iter()
            .zip(self.prefix_segments.iter())
            .all(|(a, b)| a == b)
        {
            return Err(JailError::reject(raw, "escapes configured prefix"));
        }
        Ok(combined)
    }

    fn verify_local_existing(&self, raw: &str, full_segments: &[String]) -> Result<(), JailError> {
        let root = match &self.local_root {
            Some(r) => r,
            None => return Ok(()),
        };
        let effective_root = self.effective_local_root(root);

        let mut current = root.to_path_buf();
        for seg in full_segments {
            current.push(seg);
            match fs::symlink_metadata(&current) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        verify_symlink_target(&effective_root, &current, raw)?;
                    }
                }
                Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
                    // Missing leaf is allowed to surface as a backend not-found error.
                    return verify_canonical_prefix(&effective_root, &current, raw, true);
                }
                Err(source) => {
                    return Err(JailError::Io {
                        path: current,
                        source,
                    });
                }
            }
        }

        if current.exists() {
            verify_canonical_prefix(&effective_root, &current, raw, false)?;
        }
        Ok(())
    }

    fn effective_local_root(&self, root: &Path) -> PathBuf {
        let mut effective = root.to_path_buf();
        for seg in &self.prefix_segments {
            effective.push(seg);
        }
        fs::canonicalize(&effective).unwrap_or_else(|_| root.to_path_buf())
    }
}

fn verify_local_ancestors(
    root: &Path,
    raw: &str,
    full_segments: &[String],
) -> Result<(), JailError> {
    let mut current = root.to_path_buf();
    let mut last_existing = root.to_path_buf();

    for seg in full_segments {
        current.push(seg);
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    verify_symlink_target(root, &current, raw)?;
                }
                last_existing = current.clone();
            }
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
                break;
            }
            Err(source) => {
                return Err(JailError::Io {
                    path: current,
                    source,
                });
            }
        }
    }

    let canon = fs::canonicalize(&last_existing).map_err(|source| JailError::Io {
        path: last_existing,
        source,
    })?;
    if !canon.starts_with(root) {
        return Err(JailError::reject(raw, "resolved path escapes jail root"));
    }
    Ok(())
}

fn verify_symlink_target(root: &Path, link_path: &Path, raw: &str) -> Result<(), JailError> {
    // Canonicalizing a dangling symlink returns NotFound, which we reject outright.
    let resolved = fs::canonicalize(link_path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            JailError::reject(raw, "dangling symlink is forbidden inside jail")
        } else {
            JailError::Io {
                path: link_path.to_path_buf(),
                source,
            }
        }
    })?;
    if !resolved.starts_with(root) {
        return Err(JailError::reject(raw, "symlink target escapes jail root"));
    }
    Ok(())
}

fn verify_canonical_prefix(
    root: &Path,
    candidate: &Path,
    raw: &str,
    allow_missing: bool,
) -> Result<(), JailError> {
    let mut probe = candidate;
    while !probe.exists() {
        if !allow_missing {
            return Err(JailError::reject(raw, "path does not exist"));
        }
        match probe.parent() {
            Some(parent) => probe = parent,
            None => return Err(JailError::reject(raw, "path escapes jail root")),
        }
    }
    let canon = fs::canonicalize(probe).map_err(|source| JailError::Io {
        path: probe.to_path_buf(),
        source,
    })?;
    if !canon.starts_with(root) {
        return Err(JailError::reject(raw, "resolved path escapes jail root"));
    }
    Ok(())
}

fn parse_optional_prefix(prefix: Option<&str>) -> Result<Vec<String>, JailError> {
    match prefix {
        None => Ok(Vec::new()),
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed == "/" {
                return Ok(Vec::new());
            }
            parse_input_segments(trimmed, false)
        }
    }
}

fn parse_input_segments(raw: &str, allow_root: bool) -> Result<Vec<String>, JailError> {
    if raw.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(JailError::reject(raw, "contains NUL or control character"));
    }
    if raw.contains('\\') {
        return Err(JailError::reject(raw, "backslash is not allowed"));
    }

    if raw.is_empty() || raw == "/" {
        if allow_root {
            return Ok(Vec::new());
        }
        return Err(JailError::reject(raw, "root or empty path is not allowed"));
    }

    if raw.starts_with('/') {
        return Err(JailError::reject(raw, "leading '/' is not allowed"));
    }

    if has_drive_prefix(raw) {
        return Err(JailError::reject(raw, "drive-letter prefix is forbidden"));
    }

    let mut segments = Vec::new();
    for seg in raw.split('/') {
        if seg.is_empty() {
            continue;
        }
        if seg == "." || seg == ".." {
            return Err(JailError::reject(
                raw,
                "'.' and '..' segments are forbidden",
            ));
        }
        if has_drive_prefix(seg) {
            return Err(JailError::reject(raw, "drive-letter prefix is forbidden"));
        }
        let mut comps = Path::new(seg).components();
        match (comps.next(), comps.next()) {
            (Some(Component::Normal(_)), None) => segments.push(seg.to_string()),
            _ => return Err(JailError::reject(raw, "invalid path segment")),
        }
    }

    if segments.is_empty() {
        if allow_root {
            return Ok(Vec::new());
        }
        return Err(JailError::reject(raw, "empty path is not allowed"));
    }

    Ok(segments)
}

fn has_drive_prefix(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}
