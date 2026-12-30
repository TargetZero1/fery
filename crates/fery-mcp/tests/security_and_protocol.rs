use bytes::Bytes;
use fery_cloud::CloudBackend;
use fery_core::{AuthRef, ProfileStore, Protocol, RemoteProfile, StorageBackend};
use fery_mcp::{McpConfig, McpServer, PathJail, redact_secrets, serve_io};
use serde_json::{Value, json};
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use tempfile::tempdir;

fn make_server(
    root: &Path,
    prefix: Option<&str>,
    profiles: Option<ProfileStore>,
    config: McpConfig,
) -> McpServer {
    let backend: Arc<dyn StorageBackend> = Arc::new(CloudBackend::local(root).expect("local"));
    let jail = PathJail::local(root, prefix).expect("jail");
    McpServer::new(backend, jail, profiles, config)
}

async fn send_lines(server: &McpServer, lines: &[String]) -> Vec<Value> {
    let input = lines.join("\n") + "\n";
    let mut output = Vec::new();
    serve_io(server, Cursor::new(input.into_bytes()), &mut output)
        .await
        .expect("serve_io");
    let text = String::from_utf8(output).expect("utf8 output");
    text.lines()
        .map(|l| serde_json::from_str::<Value>(l).expect("valid single-line JSON-RPC"))
        .collect()
}

fn tool_call_payload(res: &Value) -> (bool, Value) {
    let result = res.get("result").expect("result object");
    let is_error = result
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let text = result["content"][0]["text"].as_str().expect("text block");
    let parsed = serde_json::from_str::<Value>(text).unwrap_or_else(|_| Value::String(text.into()));
    (is_error, parsed)
}

#[test]
fn path_jail_rejects_traversal_and_control_inputs() {
    let dir = tempdir().expect("tempdir");
    let app = dir.path().join("app");
    let sibling = dir.path().join("app_secrets");
    std::fs::create_dir_all(&app).expect("mkdir app");
    std::fs::create_dir_all(&sibling).expect("mkdir sibling");

    let jail = PathJail::local(dir.path(), Some("app")).expect("jail");
    for bad in [
        "../app_secrets/key.pem",
        "a/../../b",
        "./file.txt",
        "/etc/passwd",
        "sub\\file.txt",
        "C:secret.txt",
        "a\0b",
        "a\nb",
        "bad\x7fname",
    ] {
        assert!(
            jail.resolve_existing(bad, false).is_err(),
            "expected read rejection for {bad:?}"
        );
        assert!(
            jail.resolve_for_write(bad).is_err(),
            "expected write rejection for {bad:?}"
        );
    }

    assert!(jail.contains_key("app"));
    assert!(jail.contains_key("app/docs/readme.md"));
    assert!(!jail.contains_key("app_secrets/key.pem"));
    assert!(!jail.contains_key("app2/file.txt"));
    assert_eq!(jail.resolve_existing("", true).expect("root ok"), "app");
    assert_eq!(jail.resolve_existing("/", true).expect("slash ok"), "app");
    assert!(jail.resolve_for_write("").is_err());
    assert!(jail.resolve_for_write("/").is_err());
}

#[test]
fn path_jail_remote_enforces_segment_boundary() {
    let jail = PathJail::remote(Some("buckets/public")).expect("remote jail");
    assert_eq!(
        jail.resolve_existing("images/logo.png", false)
            .expect("allowed"),
        "buckets/public/images/logo.png"
    );
    assert!(jail.contains_key("buckets/public/images/logo.png"));
    assert!(!jail.contains_key("buckets/public_private/secret.txt"));
    assert!(jail.resolve_existing("../private/a", false).is_err());
    assert!(jail.resolve_for_write("images/new.png").is_ok());
    assert!(jail.resolve_for_write("").is_err());
}

#[test]
fn path_jail_blocks_escaping_and_dangling_symlinks() {
    let root = tempdir().expect("root");
    let outside = tempdir().expect("outside");
    let secret_file = outside.path().join("secret.txt");
    std::fs::write(&secret_file, b"top-secret").expect("write secret");

    let escape_link = root.path().join("escape_link");
    let dangling_link = root.path().join("dangling_link");

    let created = create_file_symlink(&secret_file, &escape_link);
    if let Err(err) = created {
        if is_privilege_error(&err) {
            eprintln!("skipping symlink creation assertion (OS privilege unavailable): {err}");
            return;
        }
        panic!("unexpected symlink error: {err}");
    }
    create_file_symlink(&outside.path().join("missing.txt"), &dangling_link)
        .expect("dangling symlink");

    let jail = PathJail::local(root.path(), None).expect("jail");
    assert!(jail.resolve_existing("escape_link", false).is_err());
    assert!(jail.resolve_for_write("escape_link").is_err());
    assert!(jail.resolve_existing("dangling_link", false).is_err());
    assert!(jail.resolve_for_write("dangling_link").is_err());
}

#[cfg(unix)]
fn create_file_symlink(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(src, dst)
}

#[cfg(windows)]
fn create_file_symlink(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(src, dst)
}

#[cfg(windows)]
fn is_privilege_error(err: &std::io::Error) -> bool {
    err.raw_os_error() == Some(1314)
}

#[cfg(not(windows))]
fn is_privilege_error(_err: &std::io::Error) -> bool {
    false
}

#[test]
fn redact_secrets_scrubs_all_common_credentials() {
    let aws_key = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
    let sts_key = ["ASIA", "1234567890ABCDEF"].concat();
    let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U";
    let pem = "-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcw\n-----END PRIVATE KEY-----";
    let sample = format!(
        "aws={aws_key} sts={sts_key}\n\
         Authorization: Bearer super-secret-bearer-token\n\
         jwt={jwt}\n\
         url=https://deploy:hunter2@storage.example.com/bucket\n\
         password=\"my-db-pass\"\n\
         secret=topsecretval\n\
         api_key: live_abc123\n\
         {pem}\n"
    );

    let cleaned = redact_secrets(&sample);
    assert!(!cleaned.contains(&aws_key));
    assert!(!cleaned.contains(&sts_key));
    assert!(!cleaned.contains("super-secret-bearer-token"));
    assert!(!cleaned.contains(jwt));
    assert!(!cleaned.contains("hunter2"));
    assert!(!cleaned.contains("my-db-pass"));
    assert!(!cleaned.contains("topsecretval"));
    assert!(!cleaned.contains("live_abc123"));
    assert!(!cleaned.contains("MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcw"));
    assert!(cleaned.contains("[REDACTED_AWS_KEY]"));
    assert!(cleaned.contains("Bearer [REDACTED]"));
    assert!(cleaned.contains("[REDACTED_JWT]"));
    assert!(cleaned.contains("https://[REDACTED]@storage.example.com/bucket"));
    assert!(cleaned.contains("[REDACTED_PEM_KEY]"));
}

#[tokio::test]
async fn protocol_supports_legacy_and_stateless_and_rejects_bad_requests() {
    let dir = tempdir().expect("tempdir");
    let server = make_server(dir.path(), None, None, McpConfig::default());

    let lines = vec![
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-11-25", "capabilities": {} }
        })
        .to_string(),
        // Notification must produce no response.
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
        // Stateless 2026-07-28 call.
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": { "_meta": { "protocolVersion": "2026-07-28" } }
        })
        .to_string(),
        // Unsupported protocol version must return -32022 with supported list.
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/list",
            "params": { "_meta": { "protocolVersion": "1999-01-01" } }
        })
        .to_string(),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "ping" }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 5, "method": "unknown/method" }).to_string(),
        "{not valid json".to_string(),
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": { "name": "fery_mkdir", "arguments": { "path": "x" } }
        })
        .to_string(),
    ];

    let replies = send_lines(&server, &lines).await;
    assert_eq!(replies.len(), 7, "notification must not emit a reply");

    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-11-25");

    assert_eq!(replies[1]["id"], 2);
    let tools = replies[1]["result"]["tools"].as_array().expect("tools");
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    assert_eq!(
        names,
        vec![
            "fery_profiles",
            "fery_list",
            "fery_stat",
            "fery_read_text",
            "fery_sync_diff"
        ]
    );
    assert!(
        tools
            .iter()
            .all(|t| t["annotations"]["readOnlyHint"] == true)
    );

    assert_eq!(replies[2]["id"], 3);
    assert_eq!(replies[2]["error"]["code"], -32022);
    assert!(replies[2]["error"]["data"]["supported"].is_array());

    assert_eq!(replies[3]["id"], 4);
    assert!(replies[3]["result"].is_object());

    assert_eq!(replies[4]["id"], 5);
    assert_eq!(replies[4]["error"]["code"], -32601);

    assert_eq!(replies[5]["error"]["code"], -32700);

    assert_eq!(replies[6]["id"], 6);
    let (is_err, body) = tool_call_payload(&replies[6]);
    assert!(is_err);
    assert!(body.as_str().unwrap().contains("read-only mode"));
}

#[tokio::test]
async fn transport_rejects_oversized_line_without_aborting_stream() {
    let dir = tempdir().expect("tempdir");
    let cfg = McpConfig {
        max_line_bytes: 1024,
        ..McpConfig::default()
    };
    let server = make_server(dir.path(), None, None, cfg);

    let huge = format!("{{\"pad\":\"{}\"}}", "a".repeat(4096));
    let ping = json!({ "jsonrpc": "2.0", "id": 9, "method": "ping" }).to_string();
    let replies = send_lines(&server, &[huge, ping]).await;

    assert_eq!(replies.len(), 2);
    assert_eq!(replies[0]["error"]["code"], -32600);
    assert_eq!(replies[1]["id"], 9);
    assert!(replies[1]["result"].is_object());
}

#[tokio::test]
async fn read_only_tools_work_end_to_end_with_bounds_and_redaction() {
    let dir = tempdir().expect("tempdir");
    let backend = CloudBackend::local(dir.path()).expect("local");
    let secret = ["AKIA", "ABCDEF1234567890"].concat();
    backend
        .write_bytes(
            "src/app.env",
            Bytes::from(format!("AWS_ACCESS_KEY_ID={secret}\nHELLO=world\n")),
        )
        .await
        .expect("write env");
    backend
        .write_bytes("src/bin.dat", Bytes::from_static(&[0x00, 0x01, 0x02]))
        .await
        .expect("write bin");
    backend
        .write_bytes("src/same.txt", Bytes::from_static(b"identical"))
        .await
        .expect("write src same");
    backend
        .write_bytes("dst/same.txt", Bytes::from_static(b"identical"))
        .await
        .expect("write dst same");
    backend
        .write_bytes("list/a.txt", Bytes::from_static(b"a"))
        .await
        .expect("write a");
    backend
        .write_bytes("list/b.txt", Bytes::from_static(b"b"))
        .await
        .expect("write b");
    backend
        .write_bytes("list/c.txt", Bytes::from_static(b"c"))
        .await
        .expect("write c");

    let profile_path = dir.path().join("profiles.toml");
    let store = ProfileStore::at_path(&profile_path);
    let mut profile = RemoteProfile::new("demo-s3", Protocol::S3);
    profile.bucket = Some("demo-bucket".to_string());
    profile.auth = AuthRef::EnvVar {
        var: "AWS_SECRET_ACCESS_KEY".to_string(),
    };
    profile
        .options
        .insert("internal_secret".to_string(), "should-not-leak".to_string());
    store.upsert_many(&[profile]).expect("upsert");

    let cfg = McpConfig {
        max_entries: 2,
        max_read_bytes: 64,
        ..McpConfig::default()
    };
    let server = make_server(dir.path(), None, Some(store), cfg);

    let reqs = vec![
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": "fery_profiles", "arguments": {} }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "fery_list", "arguments": { "path": "list" } }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "fery_stat", "arguments": { "path": "list/a.txt" } }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "fery_read_text", "arguments": { "path": "src/app.env" } }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0", "id": 5, "method": "tools/call",
            "params": { "name": "fery_read_text", "arguments": { "path": "src/bin.dat" } }
        })
        .to_string(),
        json!({
            "jsonrpc": "2.0", "id": 6, "method": "tools/call",
            "params": { "name": "fery_sync_diff", "arguments": { "src_path": "src", "dst_path": "dst" } }
        })
        .to_string(),
    ];

    let replies = send_lines(&server, &reqs).await;

    let (e1, p1) = tool_call_payload(&replies[0]);
    assert!(!e1);
    assert_eq!(p1["profiles"][0]["name"], "demo-s3");
    assert_eq!(p1["profiles"][0]["auth_kind"], "env_var");
    assert!(!p1.to_string().contains("should-not-leak"));

    let (e2, p2) = tool_call_payload(&replies[1]);
    assert!(!e2);
    assert_eq!(p2["total"], 3);
    assert_eq!(p2["truncated"], true);
    assert_eq!(p2["entries"].as_array().unwrap().len(), 2);
    assert_eq!(p2["entries"][0]["name"], "a.txt");
    assert_eq!(p2["entries"][1]["name"], "b.txt");

    let (e3, p3) = tool_call_payload(&replies[2]);
    assert!(!e3);
    assert_eq!(p3["entry"]["size"], 1);

    let (e4, p4) = tool_call_payload(&replies[3]);
    assert!(!e4);
    assert_eq!(p4["redacted"], true);
    assert!(!p4["text"].as_str().unwrap().contains(&secret));
    assert!(p4["text"].as_str().unwrap().contains("[REDACTED_AWS_KEY]"));

    let (e5, p5) = tool_call_payload(&replies[4]);
    assert!(e5);
    assert!(p5.as_str().unwrap().contains("binary"));

    let (e6, p6) = tool_call_payload(&replies[5]);
    assert!(!e6);
    assert_eq!(p6["upload"], 2);
    assert_eq!(p6["skip"], 1);
    assert_eq!(p6["total"], 3);
    assert_eq!(p6["truncated"], true);
}

#[tokio::test]
async fn sync_tools_apply_bounded_exclude_globs_and_reject_invalid_patterns() {
    let dir = tempdir().expect("tempdir");
    let backend = CloudBackend::local(dir.path()).expect("local");
    for (rel, body) in [
        ("src/keep.txt", b"keep".as_slice()),
        ("src/debug.log", b"log".as_slice()),
        ("src/node_modules/pkg.js", b"pkg".as_slice()),
        ("dst/stale.txt", b"stale".as_slice()),
    ] {
        backend
            .write_bytes(rel, Bytes::from_static(body))
            .await
            .expect("seed file");
    }

    let cfg = McpConfig {
        allow_write: true,
        ..McpConfig::default()
    };
    let server = make_server(dir.path(), None, None, cfg);
    let too_many: Vec<&str> = vec!["*.tmp"; 33];
    let too_long = "a".repeat(129);
    let reqs = vec![
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {
                "name": "fery_sync_diff",
                "arguments": { "src_path": "src", "dst_path": "dst", "exclude": ["*.log", "node_modules"] }
            }
        }).to_string(),
        json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {
                "name": "fery_sync_apply",
                "arguments": { "src_path": "src", "dst_path": "dst", "exclude": ["*.log", "node_modules"] }
            }
        }).to_string(),
        json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "fery_sync_diff", "arguments": { "src_path": "src", "dst_path": "dst", "exclude": too_many } }
        }).to_string(),
        json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "fery_sync_diff", "arguments": { "src_path": "src", "dst_path": "dst", "exclude": [too_long] } }
        }).to_string(),
        json!({
            "jsonrpc": "2.0", "id": 5, "method": "tools/call",
            "params": { "name": "fery_sync_diff", "arguments": { "src_path": "src", "dst_path": "dst", "exclude": ["../secret"] } }
        }).to_string(),
        json!({
            "jsonrpc": "2.0", "id": 6, "method": "tools/call",
            "params": { "name": "fery_sync_diff", "arguments": { "src_path": "src", "dst_path": "dst", "exclude": ["a\\b"] } }
        }).to_string(),
        json!({
            "jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": { "name": "fery_sync_diff", "arguments": { "src_path": "src", "dst_path": "dst", "exclude": ["bad\npat"] } }
        }).to_string(),
    ];

    let replies = send_lines(&server, &reqs).await;
    let (e1, p1) = tool_call_payload(&replies[0]);
    assert!(!e1);
    assert_eq!(p1["upload"], 1);
    assert_eq!(p1["excludes"], json!(["*.log", "node_modules"]));

    let (e2, p2) = tool_call_payload(&replies[1]);
    assert!(!e2);
    assert_eq!(p2["files_transferred"], 1);
    assert_eq!(p2["delete_extra"], false);
    assert!(dir.path().join("dst/keep.txt").exists());
    assert!(dir.path().join("dst/stale.txt").exists());
    assert!(!dir.path().join("dst/debug.log").exists());
    assert!(!dir.path().join("dst/node_modules/pkg.js").exists());

    for (offset, reply) in replies[2..=6].iter().enumerate() {
        let (is_err, _) = tool_call_payload(reply);
        assert!(
            is_err,
            "expected validation error for reply index {}",
            offset + 2
        );
    }
}
