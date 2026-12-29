use std::process::Command;
use tempfile::tempdir;

fn fery_bin() -> &'static str {
    env!("CARGO_BIN_EXE_fery")
}

#[test]
fn cp_with_bandwidth_and_checkpoint_transfers_and_cleans_checkpoint() {
    let dir = tempdir().expect("tempdir");
    let src = dir.path().join("src");
    let dst = dir.path().join("dst");
    let ckpt = dir.path().join("transfer.ckpt.json");
    std::fs::create_dir_all(src.join("sub")).expect("mkdir src");
    std::fs::write(src.join("a.txt"), vec![b'A'; 4096]).expect("write a");
    std::fs::write(src.join("b.txt"), vec![b'B'; 4096]).expect("write b");
    std::fs::write(src.join("sub/c.txt"), vec![b'C'; 4096]).expect("write c");

    let output = Command::new(fery_bin())
        .args([
            "cp",
            src.to_str().expect("src str"),
            dst.to_str().expect("dst str"),
            "--parallel",
            "4",
            "--verify",
            "--bandwidth",
            "2M",
            "--checkpoint",
            ckpt.to_str().expect("ckpt str"),
        ])
        .output()
        .expect("run fery cp");

    assert!(
        output.status.success(),
        "fery cp failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("[BLAKE3 verified]"), "stdout: {stdout}");
    assert_eq!(
        std::fs::read(dst.join("a.txt")).expect("read a").len(),
        4096
    );
    assert_eq!(
        std::fs::read(dst.join("b.txt")).expect("read b").len(),
        4096
    );
    assert_eq!(
        std::fs::read(dst.join("sub/c.txt")).expect("read c").len(),
        4096
    );
    assert!(!ckpt.exists(), "checkpoint should be removed on success");
}

#[test]
fn cp_rejects_invalid_bandwidth_flags() {
    let dir = tempdir().expect("tempdir");
    let src = dir.path().join("src");
    let dst = dir.path().join("dst");
    std::fs::create_dir_all(&src).expect("mkdir src");

    for bad in ["0", "bogus"] {
        let output = Command::new(fery_bin())
            .args([
                "cp",
                src.to_str().expect("src str"),
                dst.to_str().expect("dst str"),
                "--bandwidth",
                bad,
            ])
            .output()
            .expect("run fery cp bad bw");
        assert!(
            !output.status.success(),
            "expected failure for --bandwidth {bad}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("bandwidth"), "stderr: {stderr}");
    }
}
