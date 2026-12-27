//! Path-traversal protection and crash-safe atomic local file writes.

use crate::error::{FeryError, Result};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Validate a relative path from a remote source so it cannot escape a destination root.
///
/// Rejects empty paths, NUL bytes, leading slashes, Windows drive prefixes, and `..` segments.
pub fn sanitize_rel_path(raw: &str) -> Result<PathBuf> {
    if raw.is_empty() {
        return Err(FeryError::PathTraversal {
            path: raw.to_string(),
            reason: "empty relative path".to_string(),
        });
    }
    if raw.contains('\0') {
        return Err(FeryError::PathTraversal {
            path: raw.to_string(),
            reason: "contains NUL byte".to_string(),
        });
    }

    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') {
        return Err(FeryError::PathTraversal {
            path: raw.to_string(),
            reason: "absolute path is not allowed".to_string(),
        });
    }

    let mut out = PathBuf::new();
    for segment in normalized.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(FeryError::PathTraversal {
                path: raw.to_string(),
                reason: "parent directory traversal ('..') is forbidden".to_string(),
            });
        }
        if segment.len() >= 2
            && segment.as_bytes()[0].is_ascii_alphabetic()
            && segment.as_bytes()[1] == b':'
        {
            return Err(FeryError::PathTraversal {
                path: raw.to_string(),
                reason: "drive prefix is forbidden".to_string(),
            });
        }
        out.push(segment);
    }

    if out.as_os_str().is_empty() || out.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(FeryError::PathTraversal {
            path: raw.to_string(),
            reason: "path does not resolve to safe relative segments".to_string(),
        });
    }

    Ok(out)
}

/// Write `bytes` to `target` atomically via a temporary sibling file and rename.
pub fn write_atomic(target: &Path, bytes: &[u8]) -> Result<()> {
    let parent = target.parent().filter(|p| !p.as_os_str().is_empty());
    let dir = match parent {
        Some(p) => {
            fs::create_dir_all(p).map_err(|e| FeryError::io(p, e))?;
            p
        }
        None => Path::new("."),
    };

    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("fery.tmp");
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp_path = dir.join(format!(".{file_name}.fery-tmp-{pid}-{seq}"));

    let write_result = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp_path, target)?;
        Ok(())
    })();

    if let Err(err) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(FeryError::io(target, err));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_accepts_normal_nested_paths() {
        assert_eq!(
            sanitize_rel_path("assets/img/logo.png").expect("valid"),
            PathBuf::from("assets").join("img").join("logo.png")
        );
        assert_eq!(
            sanitize_rel_path("./dir\\file.txt").expect("valid"),
            PathBuf::from("dir").join("file.txt")
        );
    }

    #[test]
    fn sanitize_rejects_traversal_and_absolute_paths() {
        for bad in [
            "",
            "../secret",
            "a/../../b",
            "/etc/passwd",
            "C:\\Windows\\System32",
            "a\0b",
            ".",
        ] {
            assert!(
                sanitize_rel_path(bad).is_err(),
                "expected error for {bad:?}"
            );
        }
    }

    #[test]
    fn write_atomic_creates_and_replaces_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("nested").join("config.toml");

        write_atomic(&path, b"first").expect("first write");
        assert_eq!(fs::read(&path).expect("read"), b"first");

        write_atomic(&path, b"second").expect("second write");
        assert_eq!(fs::read(&path).expect("read"), b"second");
    }
}
