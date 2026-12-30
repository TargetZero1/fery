//! Opt-in MCP write tool handlers (only callable when `--allow-write` is enabled).

use crate::protocol::CallToolResult;
use crate::tools::{ToolContext, optional_exclude_args, required_str_arg};
use fery_core::{EntryKind, StorageBackend};
use fery_transfer::{SyncAction, SyncEngine, SyncOptions};
use serde_json::{Value, json};
use std::sync::Arc;

/// Maximum file size buffered in memory by `fery_copy` (64 MiB).
pub const HARD_MAX_COPY_BYTES: u64 = 64 * 1024 * 1024;

pub(crate) async fn dispatch_write_tool(
    ctx: &ToolContext<'_>,
    name: &str,
    args: &Value,
) -> Result<CallToolResult, String> {
    match name {
        "fery_mkdir" => handle_mkdir(ctx, args).await,
        "fery_copy" => handle_copy(ctx, args).await,
        "fery_sync_apply" => handle_sync_apply(ctx, args).await,
        other => Err(format!("unknown write tool '{other}'")),
    }
}

async fn handle_mkdir(ctx: &ToolContext<'_>, args: &Value) -> Result<CallToolResult, String> {
    let raw = required_str_arg(args, "path")?;
    let key = ctx.jail.resolve_for_write(raw).map_err(|e| e.to_string())?;
    ctx.backend.mkdir(&key).await.map_err(|e| e.to_string())?;
    Ok(CallToolResult::json_text(&json!({
        "path": key,
        "created": true,
    })))
}

async fn handle_copy(ctx: &ToolContext<'_>, args: &Value) -> Result<CallToolResult, String> {
    let raw_src = required_str_arg(args, "src_path")?;
    let raw_dst = required_str_arg(args, "dst_path")?;
    let src_key = ctx
        .jail
        .resolve_existing(raw_src, false)
        .map_err(|e| e.to_string())?;
    let dst_key = ctx
        .jail
        .resolve_for_write(raw_dst)
        .map_err(|e| e.to_string())?;

    if src_key == dst_key {
        return Err("source and destination paths must differ".to_string());
    }

    let meta = ctx
        .backend
        .stat(&src_key)
        .await
        .map_err(|e| e.to_string())?;
    if meta.kind != EntryKind::File {
        return Err(format!("source path '{src_key}' is not a regular file"));
    }
    if meta.size > HARD_MAX_COPY_BYTES {
        return Err(format!(
            "source file exceeds MCP copy limit ({} > {} bytes)",
            meta.size, HARD_MAX_COPY_BYTES
        ));
    }

    let payload = ctx
        .backend
        .read_bytes(&src_key)
        .await
        .map_err(|e| e.to_string())?;
    if payload.len() as u64 > HARD_MAX_COPY_BYTES {
        return Err(format!(
            "source file exceeds MCP copy limit ({} > {} bytes)",
            payload.len(),
            HARD_MAX_COPY_BYTES
        ));
    }
    let bytes_copied = payload.len() as u64;
    ctx.backend
        .write_bytes(&dst_key, payload)
        .await
        .map_err(|e| e.to_string())?;

    Ok(CallToolResult::json_text(&json!({
        "src_path": src_key,
        "dst_path": dst_key,
        "bytes_copied": bytes_copied,
    })))
}

async fn handle_sync_apply(ctx: &ToolContext<'_>, args: &Value) -> Result<CallToolResult, String> {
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

    if src_key == dst_key {
        return Err("source and destination paths must differ".to_string());
    }

    let opts = SyncOptions {
        verify_hash,
        delete_extra: false,
        verify_integrity: verify_hash,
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

    for item in &plan.items {
        if item.action == SyncAction::DeleteExtra {
            return Err("delete_extra is never permitted over MCP".to_string());
        }
        if !ctx.jail.contains_key(&item.dst_path) {
            return Err(format!(
                "sync target '{}' escapes configured jail prefix",
                item.dst_path
            ));
        }
        if matches!(item.action, SyncAction::Upload | SyncAction::Update)
            && ctx.jail.local_root().is_some()
        {
            ctx.jail
                .resolve_for_write(&strip_prefix(&item.dst_path, ctx.jail.prefix_segments()))
                .map_err(|e| e.to_string())?;
        }
    }

    let (upload, update, skip, _delete) = plan.counts();
    let backend: Arc<dyn StorageBackend> = Arc::clone(ctx.backend);
    let summary = SyncEngine::apply(Arc::clone(&backend), backend, &plan, opts, None, None)
        .await
        .map_err(|e| e.to_string())?;

    Ok(CallToolResult::json_text(&json!({
        "src_path": src_key,
        "dst_path": dst_key,
        "excludes": excludes,
        "upload": upload,
        "update": update,
        "skip": skip,
        "files_transferred": summary.files_transferred,
        "bytes_transferred": summary.bytes_transferred,
        "verified": summary.verified,
        "delete_extra": false,
    })))
}

fn strip_prefix(full_key: &str, prefix: &[String]) -> String {
    if prefix.is_empty() {
        return full_key.to_string();
    }
    let segs: Vec<&str> = full_key.split('/').filter(|s| !s.is_empty()).collect();
    if segs.len() > prefix.len() {
        segs[prefix.len()..].join("/")
    } else {
        String::new()
    }
}
