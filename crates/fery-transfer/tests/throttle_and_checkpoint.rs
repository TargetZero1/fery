use bytes::Bytes;
use fery_cloud::CloudBackend;
use fery_core::{FeryError, StorageBackend};
use fery_transfer::{
    BandwidthLimiter, TransferCheckpoint, TransferControl, TransferEngine, TransferOptions,
};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::tempdir;

#[tokio::test]
async fn bandwidth_limiter_paces_large_chunks_without_deadlock() {
    assert!(BandwidthLimiter::from_option(None).is_none());
    assert!(BandwidthLimiter::from_option(Some(0)).is_none());

    // 200 KiB/s -> burst is 64 KiB; consuming 128 KiB must wait ~320 ms after burst.
    let limiter = BandwidthLimiter::new(200 * 1024);
    let start = Instant::now();
    limiter.acquire(128 * 1024, None).await.expect("acquire");
    let elapsed = start.elapsed();
    assert!(
        elapsed >= Duration::from_millis(200),
        "expected pacing delay, got {elapsed:?}"
    );
}

#[tokio::test]
async fn bandwidth_limiter_respects_cancellation() {
    let limiter = BandwidthLimiter::new(64 * 1024);
    let ctrl = TransferControl::new();
    // Drain the initial burst first.
    limiter
        .acquire(64 * 1024, Some(&ctrl))
        .await
        .expect("burst");
    ctrl.cancel();
    let err = limiter.acquire(64 * 1024, Some(&ctrl)).await;
    assert!(matches!(err, Err(FeryError::Cancelled)));
}

#[test]
fn checkpoint_roundtrips_and_invalidates_on_root_or_size_mismatch() {
    let dir = tempdir().expect("tempdir");
    let cp_path = dir.path().join("job.fery-checkpoint.json");

    let mut cp = TransferCheckpoint::load_or_new(&cp_path, "src", "dst").expect("new");
    assert!(cp.completed.is_empty());
    cp.mark_completed("a.bin".to_string(), 1024, Some("abc".to_string()));
    cp.save(&cp_path).expect("save");

    let loaded = TransferCheckpoint::load_or_new(&cp_path, "src", "dst").expect("load");
    assert!(loaded.is_completed("a.bin", 1024));
    assert!(!loaded.is_completed("a.bin", 2048));
    assert!(!loaded.is_completed("b.bin", 1024));

    // Different roots reset cleanly instead of reusing stale completions.
    let different = TransferCheckpoint::load_or_new(&cp_path, "other", "dst").expect("diff");
    assert!(different.completed.is_empty());

    TransferCheckpoint::remove_if_exists(&cp_path).expect("remove");
    assert!(!cp_path.exists());
    // Removing an already missing file is a no-op.
    TransferCheckpoint::remove_if_exists(&cp_path).expect("remove missing");
}

#[tokio::test]
async fn copy_tree_resumes_from_checkpoint_and_cleans_up_on_success() {
    let src_dir = tempdir().expect("src");
    let dst_dir = tempdir().expect("dst");
    let cp_dir = tempdir().expect("cp");
    let cp_path = cp_dir.path().join("resume.json");

    let src: Arc<dyn StorageBackend> = Arc::new(CloudBackend::local(src_dir.path()).expect("src"));
    let dst: Arc<dyn StorageBackend> = Arc::new(CloudBackend::local(dst_dir.path()).expect("dst"));

    src.write_bytes("one.txt", Bytes::from_static(b"11111"))
        .await
        .expect("write one");
    src.write_bytes("two.txt", Bytes::from_static(b"22222"))
        .await
        .expect("write two");

    // Pre-seed checkpoint claiming one.txt is already copied, and place a sentinel in dst.
    dst.write_bytes("one.txt", Bytes::from_static(b"KEEP!"))
        .await
        .expect("seed sentinel");
    let mut cp = TransferCheckpoint::new("", "");
    cp.mark_completed("one.txt".to_string(), 5, None);
    cp.save(&cp_path).expect("save seed");

    let summary = TransferEngine::copy_tree_with_control(
        src,
        "",
        Arc::clone(&dst),
        "",
        TransferOptions {
            concurrency: 2,
            verify_integrity: true,
            max_bytes_per_sec: None,
            checkpoint_path: Some(cp_path.clone()),
        },
        None,
        None,
    )
    .await
    .expect("resume copy");

    assert_eq!(summary.files_transferred, 2);
    // Only two.txt was newly transferred; one.txt kept its pre-existing sentinel.
    assert_eq!(summary.bytes_transferred, 5);
    assert_eq!(
        dst.read_bytes("one.txt").await.expect("read one"),
        Bytes::from_static(b"KEEP!")
    );
    assert_eq!(
        dst.read_bytes("two.txt").await.expect("read two"),
        Bytes::from_static(b"22222")
    );
    // Checkpoint is deleted automatically once all planned files finish.
    assert!(!cp_path.exists());
}
