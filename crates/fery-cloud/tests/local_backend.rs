use bytes::Bytes;
use fery_cloud::CloudBackend;
use fery_core::{EntryKind, StorageBackend};

#[tokio::test]
async fn local_backend_crud_and_cache_invalidation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backend = CloudBackend::local(dir.path()).expect("local backend");

    backend.mkdir("docs").await.expect("mkdir");
    backend
        .write_bytes("docs/hello.txt", Bytes::from_static(b"hello fery"))
        .await
        .expect("write");

    let entries = backend.list("docs").await.expect("list");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "hello.txt");
    assert_eq!(entries[0].kind, EntryKind::File);
    assert_eq!(entries[0].size, 10);

    let meta = backend.stat("docs/hello.txt").await.expect("stat");
    assert_eq!(meta.size, 10);

    let data = backend.read_bytes("docs/hello.txt").await.expect("read");
    assert_eq!(&data[..], b"hello fery");

    // Writing a second file must invalidate the parent listing cache.
    backend
        .write_bytes("docs/world.txt", Bytes::from_static(b"12345"))
        .await
        .expect("write second");
    let entries_after = backend.list("docs").await.expect("list after write");
    assert_eq!(entries_after.len(), 2);

    backend.delete("docs/hello.txt").await.expect("delete");
    let entries_final = backend.list("docs").await.expect("list after delete");
    assert_eq!(entries_final.len(), 1);
    assert_eq!(entries_final[0].name, "world.txt");
}
