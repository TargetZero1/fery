//! Semaphore-bounded parallel transfer planner and executor.

use crate::checkpoint::TransferCheckpoint;
use crate::control::TransferControl;
use crate::hash::blake3_hex;
use crate::throttle::BandwidthLimiter;
use fery_core::{
    FeryError, Result, StorageBackend, TransferProgress, TransferSummary, sanitize_rel_path,
};
use futures::stream::{FuturesUnordered, StreamExt};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use tokio::sync::{Mutex, Semaphore, mpsc};

/// Minimum and maximum permitted concurrent transfer tasks (ADR 003 FD guardrail).
pub const MIN_CONCURRENCY: usize = 1;
pub const MAX_CONCURRENCY: usize = 64;

/// Controls concurrency, integrity verification, throttling, and resume checkpoints.
#[derive(Debug, Clone)]
pub struct TransferOptions {
    pub concurrency: usize,
    pub verify_integrity: bool,
    pub max_bytes_per_sec: Option<u64>,
    pub checkpoint_path: Option<PathBuf>,
}

impl Default for TransferOptions {
    fn default() -> Self {
        Self {
            concurrency: 8,
            verify_integrity: false,
            max_bytes_per_sec: None,
            checkpoint_path: None,
        }
    }
}

impl TransferOptions {
    pub fn clamped_concurrency(&self) -> usize {
        self.concurrency.clamp(MIN_CONCURRENCY, MAX_CONCURRENCY)
    }
}

#[derive(Debug, Clone)]
struct PlannedFile {
    src_path: String,
    dst_path: String,
    size: u64,
}

/// Executes single-file and recursive directory transfers between any two `StorageBackend`s.
pub struct TransferEngine;

impl TransferEngine {
    pub async fn copy_tree(
        src: Arc<dyn StorageBackend>,
        src_root: &str,
        dst: Arc<dyn StorageBackend>,
        dst_root: &str,
        opts: TransferOptions,
        progress_tx: Option<mpsc::Sender<TransferProgress>>,
    ) -> Result<TransferSummary> {
        Self::copy_tree_with_control(src, src_root, dst, dst_root, opts, progress_tx, None).await
    }

    pub async fn copy_tree_with_control(
        src: Arc<dyn StorageBackend>,
        src_root: &str,
        dst: Arc<dyn StorageBackend>,
        dst_root: &str,
        opts: TransferOptions,
        progress_tx: Option<mpsc::Sender<TransferProgress>>,
        control: Option<TransferControl>,
    ) -> Result<TransferSummary> {
        let started = Instant::now();
        if let Some(ctrl) = &control {
            ctrl.wait_if_paused().await?;
        }
        let plan = plan_copy(src.as_ref(), src_root, dst_root).await?;
        let files_total = plan.len() as u64;
        let bytes_total: u64 = plan.iter().map(|f| f.size).sum();

        let norm_src = src_root.trim().trim_matches('/').replace('\\', "/");
        let norm_dst = dst_root.trim().trim_matches('/').replace('\\', "/");
        let checkpoint = match &opts.checkpoint_path {
            Some(path) => Some(Arc::new(Mutex::new((
                path.clone(),
                TransferCheckpoint::load_or_new(path, &norm_src, &norm_dst)?,
            )))),
            None => None,
        };
        let limiter = BandwidthLimiter::from_option(opts.max_bytes_per_sec).map(Arc::new);

        let semaphore = Arc::new(Semaphore::new(opts.clamped_concurrency()));
        let files_done = Arc::new(AtomicU64::new(0));
        let bytes_done = Arc::new(AtomicU64::new(0));
        let mut tasks = FuturesUnordered::new();

        for item in plan {
            if let Some(cp) = &checkpoint
                && cp.lock().await.1.is_completed(&item.dst_path, item.size)
            {
                let done_f = files_done.fetch_add(1, Ordering::Relaxed) + 1;
                let done_b = bytes_done.fetch_add(item.size, Ordering::Relaxed) + item.size;
                if let Some(sender) = &progress_tx {
                    let _ = sender
                        .send(TransferProgress {
                            files_total,
                            files_done: done_f,
                            bytes_total,
                            bytes_done: done_b,
                            current_path: item.dst_path,
                        })
                        .await;
                }
                continue;
            }

            let src = Arc::clone(&src);
            let dst = Arc::clone(&dst);
            let sem = Arc::clone(&semaphore);
            let files_done = Arc::clone(&files_done);
            let bytes_done = Arc::clone(&bytes_done);
            let tx = progress_tx.clone();
            let ctrl = control.clone();
            let cp = checkpoint.clone();
            let lim = limiter.clone();
            let verify = opts.verify_integrity;

            tasks.push(tokio::spawn(async move {
                if let Some(c) = &ctrl {
                    c.wait_if_paused().await?;
                }
                let _permit = sem
                    .acquire_owned()
                    .await
                    .map_err(|_| FeryError::backend("transfer", "semaphore closed"))?;

                if let Some(c) = &ctrl {
                    c.wait_if_paused().await?;
                }
                let payload = src.read_bytes(&item.src_path).await?;
                let payload_len = payload.len() as u64;
                if let Some(limiter) = &lim {
                    limiter.acquire(payload_len, ctrl.as_ref()).await?;
                }
                let expected_hash = verify.then(|| blake3_hex(&payload));

                if let Some(c) = &ctrl {
                    c.wait_if_paused().await?;
                }
                dst.write_bytes(&item.dst_path, payload).await?;

                if let Some(expected) = &expected_hash {
                    let read_back = dst.read_bytes(&item.dst_path).await?;
                    let actual = blake3_hex(&read_back);
                    if actual != *expected {
                        return Err(FeryError::IntegrityMismatch {
                            path: item.dst_path,
                            expected: expected.clone(),
                            actual,
                        });
                    }
                }

                if let Some(cp_mutex) = &cp {
                    let mut guard = cp_mutex.lock().await;
                    let (cp_path, state) = &mut *guard;
                    state.mark_completed(item.dst_path.clone(), payload_len, expected_hash);
                    state.save(cp_path)?;
                }

                let done_f = files_done.fetch_add(1, Ordering::Relaxed) + 1;
                let done_b = bytes_done.fetch_add(payload_len, Ordering::Relaxed) + payload_len;
                if let Some(sender) = tx {
                    let _ = sender
                        .send(TransferProgress {
                            files_total,
                            files_done: done_f,
                            bytes_total,
                            bytes_done: done_b,
                            current_path: item.dst_path,
                        })
                        .await;
                }
                Ok::<u64, FeryError>(payload_len)
            }));
        }

        let mut transferred_bytes = 0u64;
        while let Some(joined) = tasks.next().await {
            if let Some(ctrl) = &control
                && ctrl.is_cancelled()
            {
                return Err(FeryError::Cancelled);
            }
            let len = joined
                .map_err(|e| FeryError::backend("transfer", format!("task join failed: {e}")))??;
            transferred_bytes += len;
        }

        if let Some(cp_path) = &opts.checkpoint_path {
            TransferCheckpoint::remove_if_exists(cp_path)?;
        }

        Ok(TransferSummary {
            files_transferred: files_total,
            bytes_transferred: transferred_bytes,
            elapsed: started.elapsed(),
            verified: opts.verify_integrity,
        })
    }
}

async fn plan_copy(
    src: &dyn StorageBackend,
    src_root: &str,
    dst_root: &str,
) -> Result<Vec<PlannedFile>> {
    let norm_src = src_root.trim().trim_matches('/').replace('\\', "/");
    let norm_dst = dst_root.trim().trim_matches('/').replace('\\', "/");

    let root_meta = src.stat(&norm_src).await?;
    if root_meta.is_file() {
        let name = root_meta.name.clone();
        let safe_name = sanitize_rel_path(&name)?
            .to_string_lossy()
            .replace('\\', "/");
        let dst_path = join_posix(&norm_dst, &safe_name);
        return Ok(vec![PlannedFile {
            src_path: norm_src,
            dst_path,
            size: root_meta.size,
        }]);
    }

    let mut queue = VecDeque::new();
    queue.push_back(norm_src.clone());
    let mut files = Vec::new();

    while let Some(dir) = queue.pop_front() {
        for entry in src.list(&dir).await? {
            if entry.is_dir() {
                queue.push_back(entry.path);
            } else if entry.is_file() {
                let rel = strip_root_prefix(&entry.path, &norm_src);
                let safe_rel = sanitize_rel_path(rel)?.to_string_lossy().replace('\\', "/");
                files.push(PlannedFile {
                    src_path: entry.path,
                    dst_path: join_posix(&norm_dst, &safe_rel),
                    size: entry.size,
                });
            }
        }
    }

    Ok(files)
}

fn strip_root_prefix<'a>(full: &'a str, root: &str) -> &'a str {
    if root.is_empty() {
        return full.trim_start_matches('/');
    }
    full.strip_prefix(root)
        .map(|s| s.trim_start_matches('/'))
        .unwrap_or(full.trim_start_matches('/'))
}

fn join_posix(prefix: &str, rel: &str) -> String {
    if prefix.is_empty() {
        rel.to_string()
    } else {
        format!("{prefix}/{rel}")
    }
}
