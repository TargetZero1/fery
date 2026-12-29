use bytes::Bytes;
use fery_cloud::CloudBackend;
use fery_core::{FeryError, StorageBackend};
use fery_transfer::{TransferControl, TransferEngine, TransferOptions, blake3_hex};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

#[tokio::test]
async fn parallel_copy_transfers_50_nested_files_with_blake3_verification() {
    let src_dir = tempfile::tempdir().expect("src tempdir");
    let dst_dir = tempfile::tempdir().expect("dst tempdir");
    let src = Arc::new(CloudBackend::local(src_dir.path()).expect("src backend"));
    let dst = Arc::new(CloudBackend::local(dst_dir.path()).expect("dst backend"));

    let mut expected_hashes = Vec::new();
    for i in 0..50usize {
        let rel = format!("batch/group_{}/file_{i:02}.bin", i % 5);
        let payload = Bytes::from(vec![(i as u8).wrapping_mul(17); 4096 + i * 13]);
        expected_hashes.push((rel.clone(), blake3_hex(&payload)));
        src.write_bytes(&rel, payload).await.expect("seed write");
    }

    let (tx, mut rx) = mpsc::channel(64);
    let summary = TransferEngine::copy_tree(
        src,
        "batch",
        Arc::clone(&dst) as Arc<dyn StorageBackend>,
        "mirror",
        TransferOptions {
            concurrency: 8,
            verify_integrity: true,
            ..TransferOptions::default()
        },
        Some(tx),
    )
    .await
    .expect("copy_tree");

    let mut progress_events = 0usize;
    while rx.try_recv().is_ok() {
        progress_events += 1;
    }

    assert_eq!(summary.files_transferred, 50);
    assert!(summary.verified);
    assert_eq!(progress_events, 50);

    for (rel, expected_hash) in expected_hashes {
        let mirrored_rel = rel.replacen("batch/", "mirror/", 1);
        let copied = dst.read_bytes(&mirrored_rel).await.expect("read mirrored");
        assert_eq!(
            blake3_hex(&copied),
            expected_hash,
            "hash mismatch for {rel}"
        );
    }
}

#[tokio::test]
async fn cancelled_transfer_returns_cancelled_error() {
    let src_dir = tempfile::tempdir().expect("src tempdir");
    let dst_dir = tempfile::tempdir().expect("dst tempdir");
    let src = Arc::new(CloudBackend::local(src_dir.path()).expect("src backend"));
    let dst = Arc::new(CloudBackend::local(dst_dir.path()).expect("dst backend"));
    src.write_bytes("one.txt", Bytes::from_static(b"hello"))
        .await
        .expect("seed");

    let ctrl = TransferControl::new();
    ctrl.cancel();

    let err = TransferEngine::copy_tree_with_control(
        src,
        "one.txt",
        dst,
        "out",
        TransferOptions::default(),
        None,
        Some(ctrl),
    )
    .await
    .expect_err("expected cancelled");
    assert!(matches!(err, FeryError::Cancelled));
}

#[tokio::test]
async fn paused_transfer_resumes_and_verifies() {
    let src_dir = tempfile::tempdir().expect("src tempdir");
    let dst_dir = tempfile::tempdir().expect("dst tempdir");
    let src = Arc::new(CloudBackend::local(src_dir.path()).expect("src backend"));
    let dst = Arc::new(CloudBackend::local(dst_dir.path()).expect("dst backend"));
    let payload = Bytes::from(vec![42u8; 8192]);
    let expected = blake3_hex(&payload);
    src.write_bytes("file.bin", payload).await.expect("seed");

    let ctrl = TransferControl::new();
    ctrl.pause();
    let resume_ctrl = ctrl.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(60)).await;
        resume_ctrl.resume();
    });

    let summary = TransferEngine::copy_tree_with_control(
        src,
        "file.bin",
        Arc::clone(&dst) as Arc<dyn StorageBackend>,
        "out",
        TransferOptions {
            concurrency: 2,
            verify_integrity: true,
            ..TransferOptions::default()
        },
        None,
        Some(ctrl),
    )
    .await
    .expect("resume copy");

    assert_eq!(summary.files_transferred, 1);
    assert!(summary.verified);
    let copied = dst.read_bytes("out/file.bin").await.expect("read back");
    assert_eq!(blake3_hex(&copied), expected);
}
