//! `fery sync` command handler with `--bandwidth` throttling and `--exclude` glob filters.

use super::fs::{parse_bandwidth_limit, parse_size_limit, resolve_backend};
use fery_core::{FeryError, Result};
use fery_transfer::{SyncAction, SyncEngine, SyncOptions};

#[allow(clippy::too_many_arguments)]
pub async fn run(
    src_raw: &str,
    dst_raw: &str,
    apply: bool,
    delete: bool,
    verify: bool,
    parallel: usize,
    bandwidth: Option<&str>,
    excludes: Vec<String>,
    max_delete: Option<usize>,
    max_delete_size: Option<&str>,
) -> Result<()> {
    let max_bytes_per_sec = bandwidth.map(parse_bandwidth_limit).transpose()?;
    let max_delete_bytes = max_delete_size.map(parse_size_limit).transpose()?;
    let (src_backend, src_path) = resolve_backend(src_raw).await?;
    let (dst_backend, dst_path) = resolve_backend(dst_raw).await?;
    let opts = SyncOptions {
        verify_hash: verify,
        delete_extra: delete,
        concurrency: parallel,
        verify_integrity: verify,
        max_bytes_per_sec,
        excludes,
    };

    let plan = SyncEngine::diff(
        src_backend.as_ref(),
        &src_path,
        dst_backend.as_ref(),
        &dst_path,
        &opts,
    )
    .await?;
    let (up, upd, skip, del) = plan.counts();
    let del_bytes = plan.delete_bytes();
    println!(
        "Sync plan: +{up} upload, ~{upd} update, ={skip} skip, -{del} delete ({} bytes, delete {} bytes)",
        plan.transfer_bytes(),
        del_bytes
    );
    for item in &plan.items {
        if item.action == SyncAction::Skip {
            continue;
        }
        let tag = match item.action {
            SyncAction::Upload => "+",
            SyncAction::Update => "~",
            SyncAction::Skip => "=",
            SyncAction::DeleteExtra => "-",
        };
        println!("  {tag} {}", item.rel_path);
    }

    if let Some(limit) = max_delete
        && del > limit
    {
        if apply {
            return Err(FeryError::Unsupported(format!(
                "sync aborted before transfer: planned delete count ({del}) exceeds --max-delete ({limit})"
            )));
        }
        eprintln!("warning: planned delete count ({del}) exceeds --max-delete ({limit})");
    }

    if let Some(max_bytes) = max_delete_bytes {
        // Match rclone --max-delete-size 0: forbid deleting even zero-byte files.
        let exceeded = if max_bytes == 0 {
            del > 0
        } else {
            del_bytes > max_bytes
        };
        if exceeded {
            if apply {
                return Err(FeryError::Unsupported(format!(
                    "sync aborted before transfer: planned delete size ({del_bytes} bytes) exceeds --max-delete-size ({max_bytes} bytes)"
                )));
            }
            eprintln!(
                "warning: planned delete size ({del_bytes} bytes) exceeds --max-delete-size ({max_bytes} bytes)"
            );
        }
    }

    if !apply {
        println!("Dry-run only. Re-run with --apply to execute.");
        return Ok(());
    }

    let summary = SyncEngine::apply(src_backend, dst_backend, &plan, opts, None, None).await?;
    println!(
        "Applied sync: {} file(s) ({} bytes) in {:.1} ms ({:.2} MiB/s){}",
        summary.files_transferred,
        summary.bytes_transferred,
        summary.elapsed.as_secs_f64() * 1000.0,
        summary.throughput_mib_per_sec(),
        if summary.verified {
            " [BLAKE3 verified]"
        } else {
            ""
        }
    );
    Ok(())
}
