//! Dual-era MCP request dispatcher and server configuration.

use crate::jail::PathJail;
use crate::protocol::{
    DEFAULT_PROTOCOL_VERSION, JSONRPC_VERSION, JsonRpcError, JsonRpcRequest, JsonRpcResponse,
    extract_protocol_version, is_supported_protocol,
};
use crate::tools::{ToolContext, dispatch_read_tool, tool_definitions};
use fery_core::{ProfileStore, StorageBackend};
use serde_json::{Value, json};
use std::sync::Arc;

pub const DEFAULT_MAX_LINE_BYTES: usize = 1_048_576;
pub const DEFAULT_MAX_READ_BYTES: usize = 262_144;
pub const HARD_MAX_READ_BYTES: usize = 1_048_576;
pub const DEFAULT_MAX_ENTRIES: usize = 500;
pub const HARD_MAX_ENTRIES: usize = 5_000;

/// Runtime policy controlling bounds, redaction, and write gating for `McpServer`.
#[derive(Debug, Clone)]
pub struct McpConfig {
    pub allow_write: bool,
    pub max_line_bytes: usize,
    pub max_read_bytes: usize,
    pub max_entries: usize,
    pub redact_reads: bool,
    pub server_version: String,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            allow_write: false,
            max_line_bytes: DEFAULT_MAX_LINE_BYTES,
            max_read_bytes: DEFAULT_MAX_READ_BYTES,
            max_entries: DEFAULT_MAX_ENTRIES,
            redact_reads: true,
            server_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

impl McpConfig {
    pub fn clamped_max_read_bytes(&self) -> usize {
        self.max_read_bytes.clamp(1, HARD_MAX_READ_BYTES)
    }

    pub fn clamped_max_entries(&self) -> usize {
        self.max_entries.clamp(1, HARD_MAX_ENTRIES)
    }

    pub fn clamped_max_line_bytes(&self) -> usize {
        self.max_line_bytes.max(1024)
    }
}

/// Hardened stateless/legacy MCP server backed by a jailed `StorageBackend`.
pub struct McpServer {
    backend: Arc<dyn StorageBackend>,
    jail: PathJail,
    profiles: Option<ProfileStore>,
    config: McpConfig,
}

impl McpServer {
    pub fn new(
        backend: Arc<dyn StorageBackend>,
        jail: PathJail,
        profiles: Option<ProfileStore>,
        config: McpConfig,
    ) -> Self {
        Self {
            backend,
            jail,
            profiles,
            config,
        }
    }

    pub fn config(&self) -> &McpConfig {
        &self.config
    }

    /// Process a single JSON-RPC line and return a compact single-line JSON response,
    /// or `None` for notifications that carry no `id`.
    pub async fn handle_line(&self, raw_line: &str) -> Option<String> {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.len() > self.config.clamped_max_line_bytes() {
            return Some(encode_response(&JsonRpcResponse::err(
                Value::Null,
                JsonRpcError::invalid_request("request line exceeds max_line_bytes"),
            )));
        }

        let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(err) => {
                return Some(encode_response(&JsonRpcResponse::err(
                    Value::Null,
                    JsonRpcError::parse(format!("invalid JSON: {err}")),
                )));
            }
        };

        if req.jsonrpc != JSONRPC_VERSION {
            let id = req.id.unwrap_or(Value::Null);
            return Some(encode_response(&JsonRpcResponse::err(
                id,
                JsonRpcError::invalid_request("jsonrpc must be '2.0'"),
            )));
        }

        // Notifications carry no id and never receive a JSON-RPC reply.
        let id = req.id?;

        let response = self.dispatch_request(id, &req.method, req.params).await;
        Some(encode_response(&response))
    }

    async fn dispatch_request(
        &self,
        id: Value,
        method: &str,
        params: Option<Value>,
    ) -> JsonRpcResponse {
        if let Some(version) = extract_protocol_version(method, params.as_ref())
            && !is_supported_protocol(version)
        {
            return JsonRpcResponse::err(id, JsonRpcError::unsupported_protocol(version));
        }

        match method {
            "initialize" => {
                let version = extract_protocol_version(method, params.as_ref())
                    .unwrap_or(DEFAULT_PROTOCOL_VERSION);
                JsonRpcResponse::ok(
                    id,
                    json!({
                        "protocolVersion": version,
                        "capabilities": {
                            "tools": { "listChanged": false }
                        },
                        "serverInfo": {
                            "name": "fery-mcp",
                            "version": self.config.server_version,
                        }
                    }),
                )
            }
            "ping" => JsonRpcResponse::ok(id, json!({})),
            "tools/list" => JsonRpcResponse::ok(
                id,
                json!({
                    "tools": tool_definitions(self.config.allow_write)
                }),
            ),
            "tools/call" => self.handle_tool_call(id, params).await,
            other => JsonRpcResponse::err(id, JsonRpcError::method_not_found(other)),
        }
    }

    async fn handle_tool_call(&self, id: Value, params: Option<Value>) -> JsonRpcResponse {
        let Some(params_obj) = params.as_ref().and_then(Value::as_object) else {
            return JsonRpcResponse::err(
                id,
                JsonRpcError::invalid_params("tools/call requires an object params payload"),
            );
        };
        let Some(name) = params_obj.get("name").and_then(Value::as_str) else {
            return JsonRpcResponse::err(
                id,
                JsonRpcError::invalid_params("tools/call requires string field 'name'"),
            );
        };
        let args = params_obj
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if !args.is_object() {
            return JsonRpcResponse::err(
                id,
                JsonRpcError::invalid_params("tools/call field 'arguments' must be an object"),
            );
        }

        let ctx = ToolContext {
            backend: &self.backend,
            jail: &self.jail,
            profiles: self.profiles.as_ref(),
            allow_write: self.config.allow_write,
            max_read_bytes: self.config.clamped_max_read_bytes(),
            max_entries: self.config.clamped_max_entries(),
            redact_reads: self.config.redact_reads,
        };

        match dispatch_read_tool(&ctx, name, &args).await {
            Some(tool_result) => match serde_json::to_value(tool_result) {
                Ok(val) => JsonRpcResponse::ok(id, val),
                Err(err) => {
                    JsonRpcResponse::err(id, JsonRpcError::invalid_request(err.to_string()))
                }
            },
            None => JsonRpcResponse::err(
                id,
                JsonRpcError::method_not_found(&format!("unknown tool '{name}'")),
            ),
        }
    }
}

fn encode_response(resp: &JsonRpcResponse) -> String {
    serde_json::to_string(resp).unwrap_or_else(|_| {
        r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32603,"message":"encoding failed"}}"#
            .to_string()
    })
}
