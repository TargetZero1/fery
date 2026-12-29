//! Breadcrumb parsing, path jump validation, and inline file rename helpers.

use crate::app::FeryApp;
use crate::state::parent_path;
use fery_core::{EntryKind, FeryError, StorageBackend};
use gpui::Context;
use std::sync::Arc;
use tokio::sync::mpsc;

/// Maximum file size eligible for copy+delete inline rename (64 MiB).
pub const MAX_RENAME_BYTES: u64 = 64 * 1024 * 1024;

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

/// Rename a regular file across any `StorageBackend` via copy + delete without clobbering.
pub async fn rename_file_backend(
    backend: Arc<dyn StorageBackend>,
    old_path: &str,
    new_path: &str,
) -> Result<(), FeryError> {
    let meta = backend.stat(old_path).await?;
    if meta.kind != EntryKind::File {
        return Err(FeryError::Unsupported(
            "folder rename is not supported yet; copy and delete instead".to_string(),
        ));
    }
    if meta.size > MAX_RENAME_BYTES {
        return Err(FeryError::Unsupported(format!(
            "file exceeds rename limit ({} bytes)",
            MAX_RENAME_BYTES
        )));
    }
    if backend.stat(new_path).await.is_ok() {
        return Err(FeryError::Unsupported(format!(
            "target already exists: '{new_path}'"
        )));
    }
    let data = backend.read_bytes(old_path).await?;
    backend.write_bytes(new_path, data).await?;
    backend.delete(old_path).await?;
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
        if entry.is_dir() {
            self.status_banner =
                "Folder rename is not supported yet; copy and delete instead".to_string();
            cx.notify();
            return;
        }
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
    async fn rename_file_backend_preserves_bytes_and_refuses_overwrite_or_dir() {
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
        backend.mkdir("folder").await.expect("mkdir");

        assert!(
            rename_file_backend(Arc::clone(&backend), "a.txt", "taken.txt")
                .await
                .is_err()
        );
        assert!(
            rename_file_backend(Arc::clone(&backend), "folder", "folder2")
                .await
                .is_err()
        );

        rename_file_backend(Arc::clone(&backend), "a.txt", "b.txt")
            .await
            .expect("rename ok");
        assert!(backend.stat("a.txt").await.is_err());
        assert_eq!(
            backend.read_bytes("b.txt").await.expect("read b"),
            Bytes::from_static(b"hello rename")
        );
    }
}
