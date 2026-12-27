use bytes::Bytes;
use fery_core::{FeryError, Result, StorageBackend, sanitize_rel_path, write_atomic};
use fery_transfer::blake3_hex;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;

static EDIT_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct EditEvent {
    pub message: String,
    pub ok: bool,
}

pub struct EditWatchHandle {
    _watcher: RecommendedWatcher,
}

pub fn stage_temp_path(remote_path: &str) -> Result<PathBuf> {
    let safe_rel = sanitize_rel_path(remote_path)?;
    let file_name = safe_rel.file_name().ok_or_else(|| FeryError::InvalidUri {
        uri: remote_path.to_string(),
        reason: "cannot determine file name for editing".into(),
    })?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let seq = EDIT_COUNTER.fetch_add(1, Ordering::Relaxed);
    Ok(std::env::temp_dir()
        .join("fery-edit")
        .join(format!("{stamp}-{seq}"))
        .join(file_name))
}

pub async fn start_edit_session(
    backend: Arc<dyn StorageBackend>,
    remote_path: String,
    events: mpsc::Sender<EditEvent>,
) -> Result<EditWatchHandle> {
    let initial = backend.read_bytes(&remote_path).await?;
    let mut last_hash = blake3_hex(&initial);
    let local_path = stage_temp_path(&remote_path)?;
    write_atomic(&local_path, &initial)?;
    open_with_default_app(&local_path)?;

    let (raw_tx, mut raw_rx) = mpsc::channel::<()>(16);
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        if let Ok(ev) = res
            && (ev.kind.is_modify() || ev.kind.is_create())
        {
            let _ = raw_tx.try_send(());
        }
    })
    .map_err(|e| FeryError::backend("edit-watch", format!("watcher init failed: {e}")))?;

    let watch_dir = local_path
        .parent()
        .ok_or_else(|| FeryError::backend("edit-watch", "missing staging parent dir"))?;
    watcher
        .watch(watch_dir, RecursiveMode::NonRecursive)
        .map_err(|e| FeryError::backend("edit-watch", format!("watch failed: {e}")))?;

    let file_for_task = local_path.clone();
    let remote_for_task = remote_path.clone();
    tokio::spawn(async move {
        while raw_rx.recv().await.is_some() {
            tokio::time::sleep(Duration::from_millis(250)).await;
            while raw_rx.try_recv().is_ok() {}
            let Ok(bytes) = fs::read(&file_for_task) else {
                continue;
            };
            let next_hash = blake3_hex(&bytes);
            if !has_hash_changed(&last_hash, &next_hash) {
                continue;
            }
            match backend
                .write_bytes(&remote_for_task, Bytes::from(bytes))
                .await
            {
                Ok(()) => {
                    last_hash = next_hash;
                    let _ = events
                        .send(EditEvent {
                            message: format!("Saved '{remote_for_task}'"),
                            ok: true,
                        })
                        .await;
                }
                Err(err) => {
                    let _ = events
                        .send(EditEvent {
                            message: format!("Save failed on '{remote_for_task}': {err}"),
                            ok: false,
                        })
                        .await;
                }
            }
        }
    });

    Ok(EditWatchHandle { _watcher: watcher })
}

pub fn has_hash_changed(prev: &str, next: &str) -> bool {
    prev != next
}

fn open_with_default_app(path: &Path) -> Result<()> {
    #[cfg(target_os = "windows")]
    let status = Command::new("cmd")
        .args(["/C", "start", ""])
        .arg(path)
        .spawn();
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = Command::new("xdg-open").arg(path).spawn();

    status.map(|_| ()).map_err(|e| FeryError::io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_temp_path_sanitizes_and_rejects_traversal() {
        let p = stage_temp_path("configs/nginx.conf").expect("valid stage path");
        assert!(p.ends_with("nginx.conf"));
        assert!(stage_temp_path("../etc/passwd").is_err());
    }

    #[test]
    fn hash_change_helper_detects_edits() {
        assert!(!has_hash_changed("abc", "abc"));
        assert!(has_hash_changed("abc", "def"));
    }
}
