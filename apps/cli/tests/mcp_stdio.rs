use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};
use tempfile::tempdir;

fn fery_bin() -> &'static str {
    env!("CARGO_BIN_EXE_fery")
}

fn run_mcp(args: &[&str], requests: &[Value]) -> (Vec<Value>, String) {
    let mut child = Command::new(fery_bin())
        .arg("mcp")
        .args(args)
        .env("RUST_LOG", "debug")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn fery mcp");

    {
        let mut stdin = child.stdin.take().expect("stdin");
        for req in requests {
            writeln!(stdin, "{req}").expect("write request");
        }
    }

    let output = child.wait_with_output().expect("wait fery mcp");
    assert!(
        output.status.success(),
        "fery mcp exited with {:?}, stderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
    let parsed: Vec<Value> = stdout
        .lines()
        .map(|line| {
            serde_json::from_str::<Value>(line)
                .unwrap_or_else(|e| panic!("non-JSON line on stdout: {line:?} ({e})"))
        })
        .collect();
    (parsed, stderr)
}

fn call_result(resp: &Value) -> (bool, Value) {
    let result = resp.get("result").expect("result object");
    let is_err = result
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let text = result["content"][0]["text"].as_str().expect("text block");
    let parsed = serde_json::from_str::<Value>(text).unwrap_or_else(|_| Value::String(text.into()));
    (is_err, parsed)
}

#[test]
fn mcp_requires_root_or_profile() {
    let output = Command::new(fery_bin())
        .arg("mcp")
        .output()
        .expect("run fery mcp without target");
    assert!(!output.status.success());
}

#[test]
fn mcp_read_only_stdio_keeps_stdout_clean_and_blocks_writes() {
    let root = tempdir().expect("tempdir");
    let aws_key = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
    std::fs::write(
        root.path().join("notes.env"),
        format!("KEY={aws_key}\nMODE=readonly\n"),
    )
    .expect("write notes.env");

    let profiles_toml = root.path().join("profiles.toml");
    std::fs::write(
        &profiles_toml,
        r#"
[profiles.demo]
name = "demo"
protocol = "s3"
bucket = "demo-bucket"
[profiles.demo.auth]
kind = "env_var"
var = "AWS_SECRET_ACCESS_KEY"
"#,
    )
    .expect("write profiles.toml");

    let requests = vec![
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2025-11-25", "capabilities": {} }
        }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/list",
            "params": { "_meta": { "protocolVersion": "2026-07-28" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "fery_profiles", "arguments": {} }
        }),
        json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "fery_read_text", "arguments": { "path": "notes.env", "max_bytes": 64 } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 5, "method": "tools/call",
            "params": { "name": "fery_mkdir", "arguments": { "path": "blocked" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 6, "method": "tools/call",
            "params": { "name": "fery_read_text", "arguments": { "path": "../outside.txt" } }
        }),
    ];

    let root_str = root.path().to_str().expect("root str");
    let prof_str = profiles_toml.to_str().expect("prof str");
    let (replies, _stderr) = run_mcp(
        &["--root", root_str, "--profiles-path", prof_str],
        &requests,
    );

    assert_eq!(replies.len(), 6, "notification must stay silent");
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-11-25");

    let tools = replies[1]["result"]["tools"].as_array().expect("tools");
    assert_eq!(tools.len(), 5);

    let (e3, p3) = call_result(&replies[2]);
    assert!(!e3);
    assert_eq!(p3["profiles"][0]["name"], "demo");

    let (e4, p4) = call_result(&replies[3]);
    assert!(!e4);
    assert!(!p4["text"].as_str().unwrap().contains(&aws_key));
    assert!(p4["text"].as_str().unwrap().contains("[REDACTED_AWS_KEY]"));

    let (e5, p5) = call_result(&replies[4]);
    assert!(e5);
    assert!(p5.as_str().unwrap().contains("read-only mode"));
    assert!(!root.path().join("blocked").exists());

    let (e6, _p6) = call_result(&replies[5]);
    assert!(e6);
}

#[test]
fn mcp_allow_write_respects_prefix_and_preserves_extra_files() {
    let root = tempdir().expect("tempdir");
    let app = root.path().join("app");
    let secret = root.path().join("app_secrets");
    std::fs::create_dir_all(app.join("src")).expect("mkdir src");
    std::fs::create_dir_all(app.join("dst")).expect("mkdir dst");
    std::fs::create_dir_all(&secret).expect("mkdir sibling");
    std::fs::write(app.join("src/hello.txt"), b"hello mcp").expect("write hello");
    std::fs::write(app.join("dst/keep.txt"), b"keep me").expect("write keep");
    std::fs::write(secret.join("top.txt"), b"secret").expect("write secret");

    let requests = vec![
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
        json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "fery_mkdir", "arguments": { "path": "nested/dir" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "fery_copy", "arguments": { "src_path": "src/hello.txt", "dst_path": "nested/dir/hello.txt" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "fery_copy", "arguments": { "src_path": "../app_secrets/top.txt", "dst_path": "leak.txt" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 5, "method": "tools/call",
            "params": { "name": "fery_copy", "arguments": { "src_path": "src", "dst_path": "src_copy" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 6, "method": "tools/call",
            "params": { "name": "fery_copy", "arguments": { "src_path": "src/hello.txt", "dst_path": "src/hello.txt" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": { "name": "fery_sync_apply", "arguments": { "src_path": "src", "dst_path": "dst", "verify_hash": true } }
        }),
    ];

    let root_str = root.path().to_str().expect("root str");
    let (replies, _stderr) = run_mcp(
        &["--root", root_str, "--prefix", "app", "--allow-write"],
        &requests,
    );
    assert_eq!(replies.len(), 7);

    let tools = replies[0]["result"]["tools"].as_array().expect("tools");
    assert_eq!(tools.len(), 8);

    let (e2, p2) = call_result(&replies[1]);
    assert!(!e2);
    assert_eq!(p2["created"], true);
    assert!(app.join("nested/dir").is_dir());

    let (e3, p3) = call_result(&replies[2]);
    assert!(!e3);
    assert_eq!(p3["bytes_copied"], 9);
    assert_eq!(
        std::fs::read(app.join("nested/dir/hello.txt")).expect("read copied"),
        b"hello mcp"
    );

    let (e4, _p4) = call_result(&replies[3]);
    assert!(e4);
    assert!(!app.join("leak.txt").exists());

    let (e5, p5) = call_result(&replies[4]);
    assert!(e5);
    assert!(p5.as_str().unwrap().contains("not a regular file"));

    let (e6, p6) = call_result(&replies[5]);
    assert!(e6);
    assert!(p6.as_str().unwrap().contains("must differ"));

    let (e7, p7) = call_result(&replies[6]);
    assert!(!e7);
    assert_eq!(p7["upload"], 1);
    assert_eq!(p7["verified"], true);
    assert_eq!(p7["delete_extra"], false);
    assert_eq!(
        std::fs::read(app.join("dst/hello.txt")).expect("read synced"),
        b"hello mcp"
    );
    assert_eq!(
        std::fs::read(app.join("dst/keep.txt")).expect("extra file must survive"),
        b"keep me"
    );
}

#[test]
fn mcp_rejects_unsupported_protocol_version_and_control_paths() {
    let root = tempdir().expect("tempdir");
    let aws_key = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
    let env_file = root.path().join("sample.env");
    std::fs::write(&env_file, format!("TOKEN={aws_key}\n")).expect("write env");

    let requests = vec![
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/list",
            "params": { "_meta": { "protocolVersion": "1999-01-01" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "fery_read_text", "arguments": { "path": "a\\b.txt" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "fery_read_text", "arguments": { "path": "C:/Windows/win.ini" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "fery_read_text", "arguments": { "path": "bad\u{0000}name" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 5, "method": "tools/call",
            "params": { "name": "fery_read_text", "arguments": { "path": "sample.env" } }
        }),
        json!({
            "jsonrpc": "2.0", "id": 6, "method": "tools/call",
            "params": { "name": "fery_read_text", "arguments": { "path": format!("missing-{aws_key}.txt") } }
        }),
    ];

    let root_str = root.path().to_str().expect("root str");
    let (replies, _stderr) = run_mcp(&["--root", root_str, "--no-redact"], &requests);
    assert_eq!(replies.len(), 6);

    assert_eq!(replies[0]["error"]["code"], -32022);
    let supported = replies[0]["error"]["data"]["supported"]
        .as_array()
        .expect("supported array");
    assert!(supported.iter().any(|v| v == "2025-11-25"));
    assert!(supported.iter().any(|v| v == "2026-07-28"));

    for (offset, reply) in replies[1..=3].iter().enumerate() {
        let (is_err, _) = call_result(reply);
        assert!(is_err, "expected path rejection for request {}", offset + 2);
    }

    // --no-redact returns raw file content while tool error text stays redacted.
    let (e4, p4) = call_result(&replies[4]);
    assert!(!e4);
    assert!(p4["text"].as_str().unwrap().contains(&aws_key));

    let (e5, p5) = call_result(&replies[5]);
    assert!(e5);
    assert!(!p5.as_str().unwrap().contains(&aws_key));
}

#[test]
fn mcp_sync_exclude_globs_work_end_to_end_over_stdio() {
    let root = tempdir().expect("tempdir");
    let app = root.path().join("app");
    std::fs::create_dir_all(app.join("src/node_modules")).expect("mkdir nm");
    std::fs::create_dir_all(app.join("dst")).expect("mkdir dst");
    std::fs::write(app.join("src/keep.txt"), b"keep").expect("write keep");
    std::fs::write(app.join("src/debug.log"), b"log").expect("write log");
    std::fs::write(app.join("src/node_modules/pkg.js"), b"pkg").expect("write pkg");
    std::fs::write(app.join("dst/stale.txt"), b"stale").expect("write stale");

    let requests = vec![
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {
                "name": "fery_sync_diff",
                "arguments": {
                    "src_path": "src",
                    "dst_path": "dst",
                    "exclude": ["*.log", "node_modules"]
                }
            }
        }),
        json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {
                "name": "fery_sync_apply",
                "arguments": {
                    "src_path": "src",
                    "dst_path": "dst",
                    "exclude": ["*.log", "node_modules"]
                }
            }
        }),
        json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": {
                "name": "fery_sync_diff",
                "arguments": {
                    "src_path": "src",
                    "dst_path": "dst",
                    "exclude": ["../escape"]
                }
            }
        }),
    ];

    let root_str = root.path().to_str().expect("root str");
    let (replies, _stderr) = run_mcp(
        &["--root", root_str, "--prefix", "app", "--allow-write"],
        &requests,
    );
    assert_eq!(replies.len(), 3);

    let (e1, p1) = call_result(&replies[0]);
    assert!(!e1);
    assert_eq!(p1["upload"], 1);
    assert_eq!(p1["excludes"], json!(["*.log", "node_modules"]));

    let (e2, p2) = call_result(&replies[1]);
    assert!(!e2);
    assert_eq!(p2["files_transferred"], 1);
    assert_eq!(p2["delete_extra"], false);
    assert_eq!(std::fs::read(app.join("dst/keep.txt")).unwrap(), b"keep");
    assert_eq!(std::fs::read(app.join("dst/stale.txt")).unwrap(), b"stale");
    assert!(!app.join("dst/debug.log").exists());
    assert!(!app.join("dst/node_modules/pkg.js").exists());

    let (e3, _p3) = call_result(&replies[2]);
    assert!(e3);
}
