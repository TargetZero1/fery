use std::process::Command;
use tempfile::tempdir;

fn fery_bin() -> &'static str {
    env!("CARGO_BIN_EXE_fery")
}

#[test]
fn sync_excludes_skip_uploads_and_protect_destination_from_delete() {
    let dir = tempdir().expect("tempdir");
    let src = dir.path().join("src");
    let dst = dir.path().join("dst");
    std::fs::create_dir_all(src.join("node_modules")).expect("mkdir nm");
    std::fs::create_dir_all(&dst).expect("mkdir dst");

    std::fs::write(src.join("keep.txt"), b"keep-data").expect("write keep");
    std::fs::write(src.join("debug.log"), b"log-data").expect("write log");
    std::fs::write(src.join("node_modules/pkg.js"), b"pkg").expect("write pkg");

    std::fs::write(dst.join("stale.txt"), b"delete-me").expect("write stale");
    std::fs::write(dst.join("backup.bak"), b"protect-me").expect("write bak");

    let output = Command::new(fery_bin())
        .args([
            "sync",
            src.to_str().expect("src str"),
            dst.to_str().expect("dst str"),
            "--apply",
            "--delete",
            "--verify",
            "--bandwidth",
            "2M",
            "--exclude",
            "*.log",
            "--exclude",
            "node_modules",
            "--exclude",
            "*.bak",
        ])
        .output()
        .expect("run fery sync");

    assert!(
        output.status.success(),
        "fery sync failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("[BLAKE3 verified]"), "stdout: {stdout}");

    assert_eq!(std::fs::read(dst.join("keep.txt")).unwrap(), b"keep-data");
    assert!(!dst.join("debug.log").exists());
    assert!(!dst.join("node_modules/pkg.js").exists());
    assert!(!dst.join("stale.txt").exists());
    assert_eq!(
        std::fs::read(dst.join("backup.bak")).unwrap(),
        b"protect-me"
    );
}

#[test]
fn sync_rejects_invalid_bandwidth_flag() {
    let dir = tempdir().expect("tempdir");
    let src = dir.path().join("src");
    let dst = dir.path().join("dst");
    std::fs::create_dir_all(&src).expect("mkdir src");

    let output = Command::new(fery_bin())
        .args([
            "sync",
            src.to_str().expect("src str"),
            dst.to_str().expect("dst str"),
            "--bandwidth",
            "0M",
        ])
        .output()
        .expect("run fery sync bad bw");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("bandwidth"), "stderr: {stderr}");
}

#[test]
fn sync_max_delete_aborts_before_upload_or_delete() {
    let dir = tempdir().expect("tempdir");
    let src = dir.path().join("src");
    let dst = dir.path().join("dst");
    std::fs::create_dir_all(&src).expect("mkdir src");
    std::fs::create_dir_all(&dst).expect("mkdir dst");
    std::fs::write(src.join("new.txt"), b"should-not-upload").expect("write new");
    for name in ["old1.txt", "old2.txt", "old3.txt"] {
        std::fs::write(dst.join(name), b"keep").expect("write old");
    }

    let output = Command::new(fery_bin())
        .args([
            "sync",
            src.to_str().expect("src str"),
            dst.to_str().expect("dst str"),
            "--apply",
            "--delete",
            "--max-delete",
            "1",
        ])
        .output()
        .expect("run fery sync max-delete");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--max-delete"), "stderr: {stderr}");
    // Strict tripwire: neither uploads nor deletes occurred.
    assert!(!dst.join("new.txt").exists());
    for name in ["old1.txt", "old2.txt", "old3.txt"] {
        assert!(dst.join(name).exists(), "{name} should have survived");
    }
}

#[test]
fn sync_max_delete_size_aborts_before_upload_or_delete() {
    let dir = tempdir().expect("tempdir");
    let src = dir.path().join("src");
    let dst = dir.path().join("dst");
    std::fs::create_dir_all(&src).expect("mkdir src");
    std::fs::create_dir_all(&dst).expect("mkdir dst");
    std::fs::write(src.join("new.txt"), b"should-not-upload").expect("write new");
    std::fs::write(dst.join("big.bin"), vec![b'x'; 3072]).expect("write big");

    let over = Command::new(fery_bin())
        .args([
            "sync",
            src.to_str().expect("src str"),
            dst.to_str().expect("dst str"),
            "--apply",
            "--delete",
            "--max-delete-size",
            "2K",
        ])
        .output()
        .expect("run fery sync max-delete-size");
    assert!(!over.status.success());
    let stderr = String::from_utf8_lossy(&over.stderr);
    assert!(stderr.contains("--max-delete-size"), "stderr: {stderr}");
    assert!(!dst.join("new.txt").exists());
    assert!(dst.join("big.bin").exists());

    // Zero cap must also block deleting an empty 0-byte file.
    let zero_dir = tempdir().expect("zero tempdir");
    let zsrc = zero_dir.path().join("src");
    let zdst = zero_dir.path().join("dst");
    std::fs::create_dir_all(&zsrc).expect("mkdir zsrc");
    std::fs::create_dir_all(&zdst).expect("mkdir zdst");
    std::fs::write(zdst.join("empty.txt"), b"").expect("write empty");
    let zero_out = Command::new(fery_bin())
        .args([
            "sync",
            zsrc.to_str().expect("zsrc str"),
            zdst.to_str().expect("zdst str"),
            "--apply",
            "--delete",
            "--max-delete-size",
            "0",
        ])
        .output()
        .expect("run fery sync max-delete-size 0");
    assert!(!zero_out.status.success());
    assert!(zdst.join("empty.txt").exists());
}

#[test]
fn completions_generates_powershell_and_bash() {
    for shell in ["powershell", "bash"] {
        let output = Command::new(fery_bin())
            .args(["completions", shell])
            .output()
            .expect("run fery completions");
        assert!(
            output.status.success(),
            "completions {shell} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("fery"), "stdout missing fery for {shell}");
        assert!(stdout.contains("sync"), "stdout missing sync for {shell}");
    }
}
