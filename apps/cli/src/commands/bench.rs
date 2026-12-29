//! `fery bench` — reproducible local parallel transfer benchmark with BLAKE3 verification.

use bytes::Bytes;
use fery_cloud::CloudBackend;
use fery_core::{Result, StorageBackend};
use fery_transfer::{TransferEngine, TransferOptions};
use std::sync::Arc;

pub async fn run(files: usize, size_kb: usize, parallel: usize) -> Result<()> {
    let src_dir = tempfile::tempdir().map_err(|e| fery_core::FeryError::io("bench-src", e))?;
    let dst_dir = tempfile::tempdir().map_err(|e| fery_core::FeryError::io("bench-dst", e))?;
    let src = Arc::new(CloudBackend::local(src_dir.path())?);
    let dst = Arc::new(CloudBackend::local(dst_dir.path())?);

    let payload_len = size_kb * 1024;
    let template = Bytes::from(vec![0x5Au8; payload_len]);
    for i in 0..files {
        let rel = format!("bench/bucket_{}/{i:04}.bin", i % 8);
        src.write_bytes(&rel, template.clone()).await?;
    }

    let summary = TransferEngine::copy_tree(
        src,
        "bench",
        dst,
        "out",
        TransferOptions {
            concurrency: parallel,
            verify_integrity: true,
            ..TransferOptions::default()
        },
        None,
    )
    .await?;

    let elapsed_ms = summary.elapsed.as_secs_f64() * 1000.0;
    let files_per_sec = if summary.elapsed.as_secs_f64() > 0.0 {
        summary.files_transferred as f64 / summary.elapsed.as_secs_f64()
    } else {
        0.0
    };

    println!(
        "fery bench (local OpenDAL, parallel={}, BLAKE3 verified)",
        parallel.clamp(1, 64)
    );
    println!(
        "  files:      {} ({} KiB each, {:.2} MiB total)",
        summary.files_transferred,
        size_kb,
        summary.bytes_transferred as f64 / (1024.0 * 1024.0)
    );
    println!("  elapsed:    {elapsed_ms:.1} ms");
    println!(
        "  throughput: {:.2} MiB/s ({files_per_sec:.0} files/s)",
        summary.throughput_mib_per_sec()
    );
    Ok(())
}
