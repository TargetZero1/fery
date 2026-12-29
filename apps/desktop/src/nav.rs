//! Breadcrumb parsing, path jump validation, and inline file rename helpers.

use crate::app::FeryApp;
use crate::state::parent_path;
use fery_core::{EntryKind, FeryError, StorageBackend};
use gpui::Context;
use std::sync::Arc;
use tokio::sync::mpsc;

/// Maximum file size eligible for single-file copy+delete inline rename (64 MiB).
pub const MAX_RENAME_BYTES: u64 = 64 * 1024 * 1024;
/// Maximum number of files moved in a single folder rename operation.
pub const MAX_FOLDER_RENAME_FILES: usize = 500;
/// Maximum aggregate bytes moved in a single folder rename operation (128 MiB).
pub const MAX_FOLDER_RENAME_BYTES: u64 = 128 * 1024 * 1024;
/// Maximum directory depth walked during folder rename.
pub const MAX_FOLDER_RENAME_DEPTH: usize = 16;

/// Active inline rename editor state for a single row in a pane.
#[derive(Debug, Clone)]
pub struct RenameState {
    pub vis_ix: usize,
    pub old_path: String,
    pub old_name: String,
    pub draft: String,
}

/// Split a pane's relative path into clickable `(label, target_path)` breadcrumb segments.
pub fn breadcrumb_segments(current_path: &str) -> Vec<(String, String)> {
    let mut segments = vec![("/".to_string(), String::new())];
    let normalized = current_path.replace('\\', "/");
    let mut acc = String::new();

    for part in normalized.split('/') {
        let trimmed = part.trim();
        if trimmed.is_empty() || trimmed == "." {
            continue;
        }
        if !acc.is_empty() {
            acc.push('/');
        }
        acc.push_str(trimmed);
        segments.push((trimmed.to_string(), acc.clone()));
    }
    segments
}

/// Validate and normalize a user-entered `Ctrl+L` path jump target.
pub fn normalize_jump_path(raw: &str) -> Result<String, String> {
    if raw.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err("Path cannot contain control characters".to_string());
    }
    let normalized = raw.trim().replace('\\', "/");
    if normalized.is_empty() || normalized == "/" {
        return Ok(String::new());
    }
    let mut parts = Vec::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err("Parent traversal ('..') is not allowed in path jump".to_string());
        }
        if seg.len() >= 2 && seg.as_bytes()[0].is_ascii_alphabetic() && seg.as_bytes()[1] == b':' {
            return Err("Drive prefixes are not allowed in path jump".to_string());
        }
        parts.push(seg);
    }
    Ok(parts.join("/"))
}

/// Validate a single file name submitted via `F2` inline rename.
pub fn validate_rename_name(old_name: &str, raw_new: &str) -> Result<String, String> {
    let trimmed = raw_new.trim();
    if trimmed.is_empty() {
        return Err("Name cannot be empty".to_string());
    }
    if trimmed == old_name {
        return Err("Name is unchanged".to_string());
    }
    if trimmed == "." || trimmed == ".." {
        return Err("Name cannot be '.' or '..'".to_string());
    }
    if trimmed.contains('/') || trimmed.contains('\\') {
        return Err("Name cannot contain path separators".to_string());
    }
    if trimmed.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err("Name cannot contain control characters".to_string());
    }
    Ok(trimmed.to_string())
}

/// Join an item's parent directory with its new single-segment name.
pub fn join_parent_and_name(old_path: &str, new_name: &str) -> String {
    let parent = parent_path(old_path);
    if parent.is_empty() {
        new_name.to_string()
    } else {
        format!("{parent}/{new_name}")
    }
}

/// Rename a regular file or bounded directory tree across any `StorageBackend`.
///
/// Always copies and verifies every byte to the destination before deleting any source entry so
/// a mid-flight failure never causes data loss.
pub async fn rename_file_backend(
    backend: Arc<dyn StorageBackend>,
    old_path: &str,
    new_path: &str,
) -> Result<(), FeryError> {
    let meta = backend.stat(old_path).await?;
    if backend.stat(new_path).await.is_ok() {
        return Err(FeryError::Unsupported(format!(
            "target already exists: '{new_path}'"
        )));
    }
    match meta.kind {
        EntryKind::File => {
            if meta.size > MAX_RENAME_BYTES {
                return Err(FeryError::Unsupported(format!(
                    "file exceeds rename limit ({MAX_RENAME_BYTES} bytes)"
                )));
            }
            let data = backend.read_bytes(old_path).await?;
            let expected = data.len();
            backend.write_bytes(new_path, data).await?;
            let written = backend.stat(new_path).await?;
            if written.size != expected as u64 {
                return Err(FeryError::backend(
                    backend.backend_name(),
                    format!("rename verification failed for '{new_path}'"),
                ));
            }
            backend.delete(old_path).await?;
            Ok(())
        }
        EntryKind::Dir => rename_dir_backend(backend, old_path, new_path).await,
        EntryKind::Other => Err(FeryError::Unsupported(
            "only regular files and folders can be renamed".to_string(),
        )),
    }
}

async fn rename_dir_backend(
    backend: Arc<dyn StorageBackend>,
    old_path: &str,
    new_path: &str,
) -> Result<(), FeryError> {
    let clean_old = old_path.trim_end_matches('/');
    let clean_new = new_path.trim_end_matches('/');
    if clean_new == clean_old || clean_new.starts_with(&format!("{clean_old}/")) {
        return Err(FeryError::Unsupported(
            "cannot rename a folder into itself".to_string(),
        ));
    }

    let mut stack: Vec<(String, usize)> = vec![(String::new(), 0)];
    let mut rel_dirs: Vec<String> = Vec::new();
    let mut rel_files: Vec<(String, u64)> = Vec::new();
    let mut total_bytes: u64 = 0;

    while let Some((rel, depth)) = stack.pop() {
        if depth > MAX_FOLDER_RENAME_DEPTH {
            return Err(FeryError::Unsupported(format!(
                "folder exceeds rename depth limit ({MAX_FOLDER_RENAME_DEPTH})"
            )));
        }
        let abs = if rel.is_empty() {
            clean_old.to_string()
        } else {
            format!("{clean_old}/{rel}")
        };
        for entry in backend.list(&abs).await? {
            let child_rel = if rel.is_empty() {
                entry.name.clone()
            } else {
                format!("{rel}/{}", entry.name)
            };
            if entry.is_dir() {
                rel_dirs.push(child_rel.clone());
                stack.push((child_rel, depth + 1));
            } else if entry.is_file() {
                if rel_files.len() >= MAX_FOLDER_RENAME_FILES {
                    return Err(FeryError::Unsupported(format!(
                        "folder exceeds rename file limit ({MAX_FOLDER_RENAME_FILES} files)"
                    )));
                }
                total_bytes = total_bytes.saturating_add(entry.size);
                if total_bytes > MAX_FOLDER_RENAME_BYTES {
                    return Err(FeryError::Unsupported(format!(
                        "folder exceeds rename size limit ({MAX_FOLDER_RENAME_BYTES} bytes)"
                    )));
                }
                rel_files.push((child_rel, entry.size));
            }
        }
    }

    // Phase 1: Create destination root & subdirectories (shallowest first).
    backend.mkdir(clean_new).await?;
    for rel_dir in &rel_dirs {
        backend.mkdir(&format!("{clean_new}/{rel_dir}")).await?;
    }

    // Phase 2: Copy & verify every file before deleting any source entry.
    for (rel_file, _) in &rel_files {
        let src = format!("{clean_old}/{rel_file}");
        let dst = format!("{clean_new}/{rel_file}");
        let data = backend.read_bytes(&src).await?;
        let expected = data.len() as u64;
        backend.write_bytes(&dst, data).await?;
        let written = backend.stat(&dst).await?;
        if written.size != expected {
            return Err(FeryError::backend(
                backend.backend_name(),
                format!("folder rename verification failed for '{dst}'"),
            ));
        }
    }

    // Phase 3: Remove source files, then subdirectories deepest-first, then root.
    for (rel_file, _) in &rel_files {
        backend.delete(&format!("{clean_old}/{rel_file}")).await?;
    }
    for rel_dir in rel_dirs.iter().rev() {
        backend.delete(&format!("{clean_old}/{rel_dir}")).await?;
    }
    backend.delete(clean_old).await?;
    Ok(())
}

impl FeryApp {
    pub fn open_path_jump(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        self.active_pane = pane_idx;
        let current = self.panes[pane_idx].display_path();
        self.panes[pane_idx].rename = None;
        self.panes[pane_idx].path_edit = Some(current);
        self.filter_active = false;
        cx.notify();
    }

    pub fn commit_path_jump(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        let Some(draft) = self.panes[pane_idx].path_edit.take() else {
            return;
        };
        match normalize_jump_path(&draft) {
            Ok(target) => self.navigate_pane(pane_idx, target, cx),
            Err(msg) => {
                self.status_banner = format!("Error: {msg}");
                cx.notify();
            }
        }
    }

    pub fn start_inline_rename(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        let pane = &mut self.panes[pane_idx];
        let Some(vis_ix) = pane.selection.focus() else {
            return;
        };
        let Some(entry_ix) = pane.visible.get(vis_ix).copied() else {
            return;
        };
        let Some(entry) = pane.entries.get(entry_ix) else {
            return;
        };
        pane.path_edit = None;
        pane.rename = Some(RenameState {
            vis_ix,
            old_path: entry.path.clone(),
            old_name: entry.name.clone(),
            draft: entry.name.clone(),
        });
        cx.notify();
    }

    pub fn commit_inline_rename(&mut self, pane_idx: usize, cx: &mut Context<Self>) {
        let Some(state) = self.panes[pane_idx].rename.take() else {
            return;
        };
        let new_name = match validate_rename_name(&state.old_name, &state.draft) {
            Ok(n) => n,
            Err(msg) if msg == "Name is unchanged" => {
                cx.notify();
                return;
            }
            Err(msg) => {
                self.status_banner = format!("Error: {msg}");
                cx.notify();
                return;
            }
        };
        let Some(backend) = self.panes[pane_idx].backend.clone() else {
            return;
        };
        let new_path = join_parent_and_name(&state.old_path, &new_name);
        let old_path = state.old_path;
        let (tx, mut rx) = mpsc::channel(1);
        self.bridge.spawn(async move {
            let res = rename_file_backend(backend, &old_path, &new_path)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Some(res) = rx.recv().await {
                let _ = this.update(cx, |app, cx| match res {
                    Ok(()) => {
                        app.status_banner = format!("Renamed to {new_name}");
                        app.refresh_pane(pane_idx, cx);
                    }
                    Err(err) => {
                        app.panes[pane_idx].error = Some(err.clone());
                        app.status_banner = format!("Rename failed: {err}");
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use fery_cloud::CloudBackend;

    #[test]
    fn breadcrumb_segments_splits_nested_and_normalizes_slashes() {
        assert_eq!(breadcrumb_segments(""), vec![("/".into(), "".into())]);
        assert_eq!(
            breadcrumb_segments("/configs\\prod/tls/"),
            vec![
                ("/".into(), "".into()),
                ("configs".into(), "configs".into()),
                ("prod".into(), "configs/prod".into()),
                ("tls".into(), "configs/prod/tls".into()),
            ]
        );
    }

    #[test]
    fn normalize_jump_path_validates_inputs() {
        assert_eq!(normalize_jump_path("").unwrap(), "");
        assert_eq!(normalize_jump_path("/").unwrap(), "");
        assert_eq!(
            normalize_jump_path("/assets\\icons/").unwrap(),
            "assets/icons"
        );
        assert!(normalize_jump_path("../secrets").is_err());
        assert!(normalize_jump_path("C:\\Windows").is_err());
        assert!(normalize_jump_path("bad\0path").is_err());
    }

    #[test]
    fn validate_rename_name_rejects_unsafe_names() {
        assert_eq!(
            validate_rename_name("old.txt", " new.txt ").unwrap(),
            "new.txt"
        );
        for bad in ["", "   ", "old.txt", ".", "..", "a/b", "a\\b", "x\0y"] {
            assert!(
                validate_rename_name("old.txt", bad).is_err(),
                "expected rejection for {bad:?}"
            );
        }
        assert_eq!(join_parent_and_name("old.txt", "new.txt"), "new.txt");
        assert_eq!(
            join_parent_and_name("dir/sub/old.txt", "new.txt"),
            "dir/sub/new.txt"
        );
    }

    #[tokio::test]
    async fn rename_backend_moves_files_and_nested_folders_safely() {
        let dir = tempfile::tempdir().expect("tempdir");
        let backend: Arc<dyn StorageBackend> =
            Arc::new(CloudBackend::local(dir.path()).expect("local"));
        backend
            .write_bytes("a.txt", Bytes::from_static(b"hello rename"))
            .await
            .expect("write a");
        backend
            .write_bytes("taken.txt", Bytes::from_static(b"keep"))
            .await
            .expect("write taken");
        backend.mkdir("folder/sub").await.expect("mkdir nested");
        backend
            .write_bytes("folder/root.txt", Bytes::from_static(b"root-data"))
            .await
            .expect("write root");
        backend
            .write_bytes("folder/sub/leaf.txt", Bytes::from_static(b"leaf-data"))
            .await
            .expect("write leaf");
        backend.mkdir("empty").await.expect("mkdir empty");

        // Refuse overwriting existing target and renaming a folder into itself.
        assert!(
            rename_file_backend(Arc::clone(&backend), "a.txt", "taken.txt")
                .await
                .is_err()
        );
        assert!(
            rename_file_backend(Arc::clone(&backend), "folder", "folder/nested")
                .await
                .is_err()
        );

        // Single-file rename.
        rename_file_backend(Arc::clone(&backend), "a.txt", "b.txt")
            .await
            .expect("rename file ok");
        assert!(backend.stat("a.txt").await.is_err());
        assert_eq!(
            backend.read_bytes("b.txt").await.expect("read b"),
            Bytes::from_static(b"hello rename")
        );

        // Nested folder rename preserves hierarchy and removes source.
        rename_file_backend(Arc::clone(&backend), "folder", "renamed")
            .await
            .expect("rename folder ok");
        assert!(backend.stat("folder").await.is_err());
        assert_eq!(
            backend
                .read_bytes("renamed/root.txt")
                .await
                .expect("read root"),
            Bytes::from_static(b"root-data")
        );
        assert_eq!(
            backend
                .read_bytes("renamed/sub/leaf.txt")
                .await
                .expect("read leaf"),
            Bytes::from_static(b"leaf-data")
        );

        // Empty folder rename.
        rename_file_backend(Arc::clone(&backend), "empty", "empty-renamed")
            .await
            .expect("rename empty ok");
        assert!(backend.stat("empty").await.is_err());
        assert!(backend.stat("empty-renamed").await.expect("stat").is_dir());
    }
}
