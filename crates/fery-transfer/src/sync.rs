use crate::control::TransferControl;
use crate::glob::matches_any_exclude;
use crate::hash::blake3_hex;
use crate::throttle::BandwidthLimiter;
use fery_core::{
    FeryError, Result, StorageBackend, TransferProgress, TransferSummary, sanitize_rel_path,
};
use futures::stream::{FuturesUnordered, StreamExt};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use tokio::sync::{Semaphore, mpsc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncAction {
    Upload,
    Update,
    Skip,
    DeleteExtra,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncDiffItem {
    pub rel_path: String,
    pub src_path: Option<String>,
    pub dst_path: String,
    pub src_size: u64,
    pub dst_size: Option<u64>,
    pub action: SyncAction,
}

#[derive(Debug, Clone, Default)]
pub struct SyncPlan {
    pub items: Vec<SyncDiffItem>,
}

impl SyncPlan {
    pub fn counts(&self) -> (usize, usize, usize, usize) {
        let (mut up, mut upd, mut skip, mut del) = (0, 0, 0, 0);
        for item in &self.items {
            match item.action {
                SyncAction::Upload => up += 1,
                SyncAction::Update => upd += 1,
                SyncAction::Skip => skip += 1,
                SyncAction::DeleteExtra => del += 1,
            }
        }
        (up, upd, skip, del)
    }

    pub fn transfer_bytes(&self) -> u64 {
        self.items
            .iter()
            .filter(|i| matches!(i.action, SyncAction::Upload | SyncAction::Update))
            .map(|i| i.src_size)
            .sum()
    }

    pub fn delete_bytes(&self) -> u64 {
        self.items
            .iter()
            .filter(|i| i.action == SyncAction::DeleteExtra)
            .filter_map(|i| i.dst_size)
            .sum()
    }
}

#[derive(Debug, Clone)]
pub struct SyncOptions {
    pub verify_hash: bool,
    pub delete_extra: bool,
    pub concurrency: usize,
    pub verify_integrity: bool,
    pub max_bytes_per_sec: Option<u64>,
    pub excludes: Vec<String>,
}

impl Default for SyncOptions {
    fn default() -> Self {
        Self {
            verify_hash: false,
            delete_extra: false,
            concurrency: 8,
            verify_integrity: false,
            max_bytes_per_sec: None,
            excludes: Vec::new(),
        }
    }
}

pub struct SyncEngine;

impl SyncEngine {
    pub async fn diff(
        src: &dyn StorageBackend,
        src_root: &str,
        dst: &dyn StorageBackend,
        dst_root: &str,
        opts: &SyncOptions,
    ) -> Result<SyncPlan> {
        let norm_src = norm_root(src_root);
        let norm_dst = norm_root(dst_root);
        let mut src_map = walk_files(src, &norm_src).await?;
        let mut dst_map = walk_files(dst, &norm_dst).await.unwrap_or_default();

        // Excluded entries are omitted from both sides so `--delete` never removes excluded files.
        if !opts.excludes.is_empty() {
            src_map.retain(|rel, _| !matches_any_exclude(rel, &opts.excludes));
            dst_map.retain(|rel, _| !matches_any_exclude(rel, &opts.excludes));
        }

        let mut items = Vec::new();
        for (rel, (src_path, src_size)) in &src_map {
            let safe_rel = sanitize_rel_path(rel)?.to_string_lossy().replace('\\', "/");
            let dst_path = join_posix(&norm_dst, &safe_rel);
            let action = match dst_map.get(rel) {
                None => SyncAction::Upload,
                Some((_, dst_size)) if *dst_size != *src_size => SyncAction::Update,
                Some((existing_dst, _)) if opts.verify_hash => {
                    let s_bytes = src.read_bytes(src_path).await?;
                    let d_bytes = dst.read_bytes(existing_dst).await?;
                    if blake3_hex(&s_bytes) == blake3_hex(&d_bytes) {
                        SyncAction::Skip
                    } else {
                        SyncAction::Update
                    }
                }
                Some(_) => SyncAction::Skip,
            };
            items.push(SyncDiffItem {
                rel_path: safe_rel,
                src_path: Some(src_path.clone()),
                dst_path,
                src_size: *src_size,
                dst_size: dst_map.get(rel).map(|(_, sz)| *sz),
                action,
            });
        }

        if opts.delete_extra {
            for (rel, (dst_path, dst_size)) in &dst_map {
                if !src_map.contains_key(rel) {
                    let safe_rel = sanitize_rel_path(rel)?.to_string_lossy().replace('\\', "/");
                    items.push(SyncDiffItem {
                        rel_path: safe_rel,
                        src_path: None,
                        dst_path: dst_path.clone(),
                        src_size: 0,
                        dst_size: Some(*dst_size),
                        action: SyncAction::DeleteExtra,
                    });
                }
            }
        }

        Ok(SyncPlan { items })
    }

    pub async fn apply(
        src: Arc<dyn StorageBackend>,
        dst: Arc<dyn StorageBackend>,
        plan: &SyncPlan,
        opts: SyncOptions,
        progress_tx: Option<mpsc::Sender<TransferProgress>>,
        control: Option<TransferControl>,
    ) -> Result<TransferSummary> {
        let started = Instant::now();
        let to_copy: Vec<SyncDiffItem> = plan
            .items
            .iter()
            .filter(|i| matches!(i.action, SyncAction::Upload | SyncAction::Update))
            .cloned()
            .collect();
        let files_total = to_copy.len() as u64;
        let bytes_total: u64 = to_copy.iter().map(|i| i.src_size).sum();

        let sem = Arc::new(Semaphore::new(opts.concurrency.clamp(1, 64)));
        let limiter = opts
            .max_bytes_per_sec
            .filter(|r| *r > 0)
            .map(|r| Arc::new(BandwidthLimiter::new(r)));
        let files_done = Arc::new(AtomicU64::new(0));
        let bytes_done = Arc::new(AtomicU64::new(0));
        let mut tasks = FuturesUnordered::new();

        for item in to_copy {
            let src = Arc::clone(&src);
            let dst = Arc::clone(&dst);
            let sem = Arc::clone(&sem);
            let lim = limiter.clone();
            let fd = Arc::clone(&files_done);
            let bd = Arc::clone(&bytes_done);
            let tx = progress_tx.clone();
            let ctrl = control.clone();
            let verify = opts.verify_integrity;

            tasks.push(tokio::spawn(async move {
                if let Some(c) = &ctrl {
                    c.wait_if_paused().await?;
                }
                let _permit = sem
                    .acquire_owned()
                    .await
                    .map_err(|_| FeryError::backend("sync", "semaphore closed"))?;
                let src_path = item
                    .src_path
                    .ok_or_else(|| FeryError::backend("sync", "missing source path"))?;
                let payload = src.read_bytes(&src_path).await?;
                let len = payload.len() as u64;
                if let Some(l) = &lim {
                    l.acquire(len, ctrl.as_ref()).await?;
                }
                let expected = verify.then(|| blake3_hex(&payload));
                dst.write_bytes(&item.dst_path, payload).await?;
                if let Some(exp) = expected {
                    let read_back = dst.read_bytes(&item.dst_path).await?;
                    let actual = blake3_hex(&read_back);
                    if actual != exp {
                        return Err(FeryError::IntegrityMismatch {
                            path: item.dst_path,
                            expected: exp,
                            actual,
                        });
                    }
                }
                let done_f = fd.fetch_add(1, Ordering::Relaxed) + 1;
                let done_b = bd.fetch_add(len, Ordering::Relaxed) + len;
                if let Some(s) = tx {
                    let _ = s
                        .send(TransferProgress {
                            files_total,
                            files_done: done_f,
                            bytes_total,
                            bytes_done: done_b,
                            current_path: item.dst_path,
                        })
                        .await;
                }
                Ok::<u64, FeryError>(len)
            }));
        }

        let mut total_bytes = 0u64;
        while let Some(joined) = tasks.next().await {
            if let Some(c) = &control
                && c.is_cancelled()
            {
                return Err(FeryError::Cancelled);
            }
            let n = joined
                .map_err(|e| FeryError::backend("sync", format!("task join failed: {e}")))??;
            total_bytes += n;
        }

        for item in plan
            .items
            .iter()
            .filter(|i| i.action == SyncAction::DeleteExtra)
        {
            if let Some(c) = &control {
                c.wait_if_paused().await?;
            }
            dst.delete(&item.dst_path).await?;
        }

        Ok(TransferSummary {
            files_transferred: files_total,
            bytes_transferred: total_bytes,
            elapsed: started.elapsed(),
            verified: opts.verify_integrity,
        })
    }
}

async fn walk_files(
    backend: &dyn StorageBackend,
    root: &str,
) -> Result<BTreeMap<String, (String, u64)>> {
    let mut map = BTreeMap::new();
    let mut queue = VecDeque::new();
    queue.push_back(root.to_string());

    while let Some(dir) = queue.pop_front() {
        for entry in backend.list(&dir).await? {
            if entry.is_dir() {
                queue.push_back(entry.path);
            } else if entry.is_file() {
                let rel = strip_root(&entry.path, root).to_string();
                map.insert(rel, (entry.path, entry.size));
            }
        }
    }
    Ok(map)
}

fn norm_root(s: &str) -> String {
    s.trim().trim_matches('/').replace('\\', "/")
}

fn strip_root<'a>(full: &'a str, root: &str) -> &'a str {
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
