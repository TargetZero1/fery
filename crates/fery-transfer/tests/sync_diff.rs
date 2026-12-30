use bytes::Bytes;
use fery_cloud::CloudBackend;
use fery_core::StorageBackend;
use fery_transfer::{SyncAction, SyncEngine, SyncOptions};
use std::sync::Arc;

#[tokio::test]
async fn sync_diff_and_apply_handles_upload_update_skip_and_delete() {
    let src_dir = tempfile::tempdir().expect("src");
    let dst_dir = tempfile::tempdir().expect("dst");
    let src = Arc::new(CloudBackend::local(src_dir.path()).expect("src backend"));
    let dst = Arc::new(CloudBackend::local(dst_dir.path()).expect("dst backend"));

    src.write_bytes("same.txt", Bytes::from_static(b"unchanged"))
        .await
        .expect("seed");
    dst.write_bytes("same.txt", Bytes::from_static(b"unchanged"))
        .await
        .expect("seed");

    src.write_bytes("mod.txt", Bytes::from_static(b"new-val"))
        .await
        .expect("seed");
    dst.write_bytes("mod.txt", Bytes::from_static(b"old-val"))
        .await
        .expect("seed");

    src.write_bytes("added.txt", Bytes::from_static(b"hello world"))
        .await
        .expect("seed");
    dst.write_bytes("stale.txt", Bytes::from_static(b"remove me"))
        .await
        .expect("seed");

    let opts = SyncOptions {
        verify_hash: true,
        delete_extra: true,
        concurrency: 4,
        verify_integrity: true,
        max_bytes_per_sec: None,
        excludes: Vec::new(),
    };

    let plan = SyncEngine::diff(src.as_ref(), "", dst.as_ref(), "", &opts)
        .await
        .expect("diff");
    assert_eq!(plan.counts(), (1, 1, 1, 1));
    assert!(
        plan.items
            .iter()
            .any(|i| i.rel_path == "added.txt" && i.action == SyncAction::Upload)
    );
    assert!(
        plan.items
            .iter()
            .any(|i| i.rel_path == "mod.txt" && i.action == SyncAction::Update)
    );
    assert!(
        plan.items
            .iter()
            .any(|i| i.rel_path == "same.txt" && i.action == SyncAction::Skip)
    );
    assert!(
        plan.items
            .iter()
            .any(|i| i.rel_path == "stale.txt" && i.action == SyncAction::DeleteExtra)
    );

    let summary = SyncEngine::apply(
        Arc::clone(&src) as Arc<dyn StorageBackend>,
        Arc::clone(&dst) as Arc<dyn StorageBackend>,
        &plan,
        opts.clone(),
        None,
        None,
    )
    .await
    .expect("apply");
    assert_eq!(summary.files_transferred, 2);
    assert!(summary.verified);

    let after = SyncEngine::diff(src.as_ref(), "", dst.as_ref(), "", &opts)
        .await
        .expect("diff after");
    assert_eq!(after.counts(), (0, 0, 3, 0));
}
