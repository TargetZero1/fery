//! MCP tool catalog definitions and read-only tool handlers.

use crate::jail::PathJail;
use crate::protocol::{CallToolResult, ToolAnnotations, ToolDefinition};
use crate::redact::redact_secrets;
use fery_core::{AuthRef, ProfileStore, StorageBackend};
use fery_transfer::{SyncAction, SyncEngine, SyncOptions};
use serde_json::{Value, json};
use std::sync::Arc;

pub const WRITE_TOOLS: &[&str] = &["fery_mkdir", "fery_copy", "fery_sync_apply"];
pub const MAX_EXCLUDE_PATTERNS: usize = 32;
pub const MAX_EXCLUDE_PATTERN_LEN: usize = 128;

/// Return tool schemas exposed under the active write policy.
///
/// Write tools are omitted from `tools/list` when `allow_write` is `false`.
pub fn tool_definitions(allow_write: bool) -> Vec<ToolDefinition> {
    let mut tools = vec![
        ToolDefinition {
            name: "fery_profiles",
            description: "List saved Fery connection profile metadata without secrets.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only(),
        },
        ToolDefinition {
            name: "fery_list",
            description: "List directory entries inside the jailed root/prefix (capped).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Relative directory path (empty or '/' for root)." }
                },
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only(),
        },
        ToolDefinition {
            name: "fery_stat",
            description: "Fetch metadata for a single file or directory inside the jail.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Relative path inside the jail." }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only(),
        },
        ToolDefinition {
            name: "fery_read_text",
            description: "Read a bounded UTF-8 text preview from a file inside the jail.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Relative file path inside the jail." },
                    "max_bytes": { "type": "integer", "minimum": 1, "description": "Optional byte cap (clamped to server limit)." }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only(),
        },
        ToolDefinition {
            name: "fery_sync_diff",
            description: "Run a read-only dry-run sync diff between two jailed directory paths.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "src_path": { "type": "string", "description": "Relative source directory path inside the jail." },
                    "dst_path": { "type": "string", "description": "Relative destination directory path inside the jail." },
                    "verify_hash": { "type": "boolean", "description": "Compare BLAKE3 hashes for same-size files." },
                    "exclude": {
                        "type": "array",
                        "maxItems": MAX_EXCLUDE_PATTERNS,
                        "items": { "type": "string", "minLength": 1, "maxLength": MAX_EXCLUDE_PATTERN_LEN },
                        "description": "Optional exclude glob patterns (linear-time *, ?, **; max 32 items, 128 chars each)."
                    }
                },
                "required": ["src_path", "dst_path"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only(),
        },
    ];

    if allow_write {
        tools.push(ToolDefinition {
            name: "fery_mkdir",
            description: "Create a directory inside the jailed root/prefix (requires --allow-write).",
            input_schema: json!({
                "type": "object",
                "properties": { "path": { "type": "string" } },
                "required": ["path"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::write_safe(),
        });
        tools.push(ToolDefinition {
            name: "fery_copy",
            description: "Copy a file within the jailed root/prefix (requires --allow-write).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "src_path": { "type": "string" },
                    "dst_path": { "type": "string" }
                },
                "required": ["src_path", "dst_path"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::write_destructive(false),
        });
        tools.push(ToolDefinition {
            name: "fery_sync_apply",
            description: "Apply a delta sync within the jail without deleting extra files (requires --allow-write).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "src_path": { "type": "string" },
                    "dst_path": { "type": "string" },
                    "verify_hash": { "type": "boolean" },
                    "exclude": {
                        "type": "array",
                        "maxItems": MAX_EXCLUDE_PATTERNS,
                        "items": { "type": "string", "minLength": 1, "maxLength": MAX_EXCLUDE_PATTERN_LEN },
                        "description": "Optional exclude glob patterns (linear-time *, ?, **; max 32 items, 128 chars each)."
                    }
                },
                "required": ["src_path", "dst_path"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::write_destructive(true),
        });
    }

    tools
}

pub struct ToolContext<'a> {
    pub backend: &'a Arc<dyn StorageBackend>,
    pub jail: &'a PathJail,
    pub profiles: Option<&'a ProfileStore>,
    pub allow_write: bool,
    pub max_read_bytes: usize,
    pub max_entries: usize,
    pub redact_reads: bool,
}

pub async fn dispatch_read_tool(
    ctx: &ToolContext<'_>,
    name: &str,
    args: &Value,
) -> Option<CallToolResult> {
    let result = match name {
        "fery_profiles" => Some(handle_profiles(ctx)),
        "fery_list" => Some(handle_list(ctx, args).await),
        "fery_stat" => Some(handle_stat(ctx, args).await),
        "fery_read_text" => Some(handle_read_text(ctx, args).await),
        "fery_sync_diff" => Some(handle_sync_diff(ctx, args).await),
        other if WRITE_TOOLS.contains(&other) => {
            if !ctx.allow_write {
                Some(Ok(CallToolResult::error_text(format!(
                    "tool '{other}' is disabled in read-only mode (pass --allow-write to enable)"
                ))))
            } else {
                Some(crate::write_tools::dispatch_write_tool(ctx, other, args).await)
            }
        }
        _ => None,
    }?;

    Some(match result {
        Ok(call_res) => call_res,
        Err(msg) => CallToolResult::error_text(redact_secrets(&msg)),
    })
}

fn handle_profiles(ctx: &ToolContext<'_>) -> Result<CallToolResult, String> {
    let Some(store) = ctx.profiles else {
        return Ok(CallToolResult::json_text(&json!({ "profiles": [] })));
    };
    let loaded = store.load_all().map_err(|e| e.to_string())?;
    let profiles: Vec<Value> = loaded
        .into_iter()
        .map(|p| {
            let auth_kind = match p.auth {
                AuthRef::None => "none",
                AuthRef::SshKeyFile { .. } => "ssh_key_file",
                AuthRef::SshAgent => "ssh_agent",
                AuthRef::AwsProfile { .. } => "aws_profile",
                AuthRef::EnvVar { .. } => "env_var",
                AuthRef::KeychainRef { .. } => "keychain_ref",
            };
            json!({
                "name": p.name,
                "protocol": p.protocol.as_str(),
                "host": p.host,
                "port": p.port,
                "bucket": p.bucket,
                "region": p.region,
                "endpoint": p.endpoint,
                "root": p.root,
                "auth_kind": auth_kind,
            })
        })
        .collect();
    Ok(CallToolResult::json_text(&json!({ "profiles": profiles })))
}

async fn handle_list(ctx: &ToolContext<'_>, args: &Value) -> Result<CallToolResult, String> {
    let raw = optional_str_arg(args, "path")?.unwrap_or("");
    let key = ctx
        .jail
        .resolve_existing(raw, true)
        .map_err(|e| e.to_string())?;
    let mut entries = ctx.backend.list(&key).await.map_err(|e| e.to_string())?;
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let total = entries.len();
    let truncated = total > ctx.max_entries;
    entries.truncate(ctx.max_entries);

    Ok(CallToolResult::json_text(&json!({
        "path": key,
        "entries": entries,
        "total": total,
        "truncated": truncated,
    })))
}

async fn handle_stat(ctx: &ToolContext<'_>, args: &Value) -> Result<CallToolResult, String> {
    let raw = required_str_arg(args, "path")?;
    let key = ctx
        .jail
        .resolve_existing(raw, false)
        .map_err(|e| e.to_string())?;
    let entry = ctx.backend.stat(&key).await.map_err(|e| e.to_string())?;
    Ok(CallToolResult::json_text(&json!({ "entry": entry })))
}

async fn handle_read_text(ctx: &ToolContext<'_>, args: &Value) -> Result<CallToolResult, String> {
    let raw = required_str_arg(args, "path")?;
    let requested_max = match args.get("max_bytes") {
        None => ctx.max_read_bytes,
        Some(v) => {
            let n = v
                .as_u64()
                .ok_or_else(|| "argument 'max_bytes' must be a positive integer".to_string())?;
            if n == 0 {
                return Err("argument 'max_bytes' must be at least 1".to_string());
            }
            usize::try_from(n)
                .unwrap_or(ctx.max_read_bytes)
                .min(ctx.max_read_bytes)
        }
    };
    let key = ctx
        .jail
        .resolve_existing(raw, false)
        .map_err(|e| e.to_string())?;
    let bytes = ctx
        .backend
        .read_bytes(&key)
        .await
        .map_err(|e| e.to_string())?;
    let truncated = bytes.len() > requested_max;
    let slice = &bytes[..bytes.len().min(requested_max)];
    let utf8_slice = valid_utf8_prefix(slice, truncated)?;
    let text = if ctx.redact_reads {
        redact_secrets(utf8_slice)
    } else {
        utf8_slice.to_string()
    };

    Ok(CallToolResult::json_text(&json!({
        "path": key,
        "bytes_read": utf8_slice.len(),
        "truncated": truncated,
        "redacted": ctx.redact_reads,
        "text": text,
    })))
}

async fn handle_sync_diff(ctx: &ToolContext<'_>, args: &Value) -> Result<CallToolResult, String> {
    let raw_src = required_str_arg(args, "src_path")?;
    let raw_dst = required_str_arg(args, "dst_path")?;
    let verify_hash = args
        .get("verify_hash")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let excludes = optional_exclude_args(args)?;
    let src_key = ctx
        .jail
        .resolve_existing(raw_src, true)
        .map_err(|e| e.to_string())?;
    let dst_key = ctx
        .jail
        .resolve_existing(raw_dst, true)
        .map_err(|e| e.to_string())?;

    let opts = SyncOptions {
        verify_hash,
        delete_extra: false,
        excludes: excludes.clone(),
        ..SyncOptions::default()
    };
    let plan = SyncEngine::diff(
        ctx.backend.as_ref(),
        &src_key,
        ctx.backend.as_ref(),
        &dst_key,
        &opts,
    )
    .await
    .map_err(|e| e.to_string())?;
    let (upload, update, skip, _delete) = plan.counts();
    let transfer_bytes = plan.transfer_bytes();
    let total = plan.items.len();
    let truncated = total > ctx.max_entries;
    let items: Vec<Value> = plan
        .items
        .into_iter()
        .take(ctx.max_entries)
        .map(|item| {
            let action = match item.action {
                SyncAction::Upload => "upload",
                SyncAction::Update => "update",
                SyncAction::Skip => "skip",
                SyncAction::DeleteExtra => "delete_extra",
            };
            json!({
                "rel_path": item.rel_path,
                "src_path": item.src_path,
                "dst_path": item.dst_path,
                "src_size": item.src_size,
                "dst_size": item.dst_size,
                "action": action,
            })
        })
        .collect();

    Ok(CallToolResult::json_text(&json!({
        "src_path": src_key,
        "dst_path": dst_key,
        "excludes": excludes,
        "upload": upload,
        "update": update,
        "skip": skip,
        "transfer_bytes": transfer_bytes,
        "total": total,
        "truncated": truncated,
        "items": items,
    })))
}

pub(crate) fn optional_exclude_args(args: &Value) -> Result<Vec<String>, String> {
    let Some(raw) = args.get("exclude") else {
        return Ok(Vec::new());
    };
    if raw.is_null() {
        return Ok(Vec::new());
    }
    let arr = raw
        .as_array()
        .ok_or_else(|| "argument 'exclude' must be an array of glob strings".to_string())?;
    if arr.len() > MAX_EXCLUDE_PATTERNS {
        return Err(format!(
            "argument 'exclude' exceeds maximum of {MAX_EXCLUDE_PATTERNS} patterns"
        ));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let pat = item
            .as_str()
            .ok_or_else(|| "argument 'exclude' entries must be strings".to_string())?;
        let trimmed = pat.trim();
        if trimmed.is_empty() {
            return Err("argument 'exclude' patterns must not be empty".to_string());
        }
        if trimmed.chars().count() > MAX_EXCLUDE_PATTERN_LEN {
            return Err(format!(
                "argument 'exclude' pattern exceeds {MAX_EXCLUDE_PATTERN_LEN} characters"
            ));
        }
        if trimmed.chars().any(char::is_control) {
            return Err("argument 'exclude' patterns must not contain control chars".to_string());
        }
        if trimmed.contains('\\') || trimmed.split('/').any(|seg| seg == "..") {
            return Err(
                "argument 'exclude' patterns must not contain backslashes or '..'".to_string(),
            );
        }
        out.push(trimmed.to_string());
    }
    Ok(out)
}

pub(crate) fn required_str_arg<'a>(args: &'a Value, field: &str) -> Result<&'a str, String> {
    args.get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing required string argument '{field}'"))
}

fn optional_str_arg<'a>(args: &'a Value, field: &str) -> Result<Option<&'a str>, String> {
    match args.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("argument '{field}' must be a string")),
    }
}

fn valid_utf8_prefix(bytes: &[u8], truncated: bool) -> Result<&str, String> {
    if bytes.contains(&0) {
        return Err("file appears to be binary (contains NUL byte)".to_string());
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Ok(s),
        Err(err) if truncated && err.error_len().is_none() => {
            std::str::from_utf8(&bytes[..err.valid_up_to()])
                .map_err(|_| "file is not valid UTF-8 text".to_string())
        }
        Err(_) => Err("file is not valid UTF-8 text".to_string()),
    }
}
