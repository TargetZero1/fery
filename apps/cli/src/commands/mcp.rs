//! `fery mcp` — hardened opt-in stdio MCP server command.

use super::fs::backend_from_profile;
use clap::{ArgGroup, Args};
use fery_cloud::CloudBackend;
use fery_core::{FeryError, ProfileStore, Protocol, Result, StorageBackend};
use fery_mcp::{McpConfig, McpServer, PathJail, serve_stdio};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Args)]
#[command(
    group(
        ArgGroup::new("target")
            .required(true)
            .args(["profile", "root"])
    )
)]
pub struct McpArgs {
    /// Serve a saved Fery connection profile inside a jailed prefix
    #[arg(long)]
    pub profile: Option<String>,

    /// Serve a local filesystem directory jailed to this root
    #[arg(long)]
    pub root: Option<PathBuf>,

    /// Optional profiles.toml path override (defaults to OS config location)
    #[arg(long)]
    pub profiles_path: Option<PathBuf>,

    /// Restrict all MCP operations to a relative subdirectory or prefix
    #[arg(long)]
    pub prefix: Option<String>,

    /// Enable opt-in write tools (fery_mkdir, fery_copy, fery_sync_apply)
    #[arg(long)]
    pub allow_write: bool,

    /// Maximum bytes returned by fery_read_text (clamped to 1 MiB)
    #[arg(long, default_value_t = fery_mcp::server::DEFAULT_MAX_READ_BYTES)]
    pub max_bytes: usize,

    /// Maximum entries returned by fery_list and fery_sync_diff (clamped to 1..=5000)
    #[arg(long, default_value_t = fery_mcp::server::DEFAULT_MAX_ENTRIES)]
    pub max_entries: usize,

    /// Disable secret redaction on fery_read_text output (error messages remain redacted)
    #[arg(long)]
    pub no_redact: bool,
}

pub async fn run(args: McpArgs) -> Result<()> {
    let profile_store = match &args.profiles_path {
        Some(path) => Some(ProfileStore::at_path(path)),
        None => ProfileStore::default_location().ok(),
    };

    let (backend, jail): (Arc<dyn StorageBackend>, PathJail) = match (&args.root, &args.profile) {
        (Some(root), None) => {
            let abs = if root.is_absolute() {
                root.clone()
            } else {
                std::env::current_dir()
                    .map_err(|e| FeryError::io(".", e))?
                    .join(root)
            };
            let jail = PathJail::local(&abs, args.prefix.as_deref())
                .map_err(|e| FeryError::Unsupported(e.to_string()))?;
            let backend = Arc::new(CloudBackend::local(&abs)?);
            (backend, jail)
        }
        (None, Some(name)) => {
            let store = match &profile_store {
                Some(s) => s.clone(),
                None => ProfileStore::default_location()?,
            };
            let profile = store.get(name)?;
            let jail = if profile.protocol == Protocol::Local {
                let root = profile.root.as_deref().unwrap_or(".");
                PathJail::local(root, args.prefix.as_deref())
                    .map_err(|e| FeryError::Unsupported(e.to_string()))?
            } else {
                PathJail::remote(args.prefix.as_deref())
                    .map_err(|e| FeryError::Unsupported(e.to_string()))?
            };
            let backend = backend_from_profile(&profile).await?;
            (backend, jail)
        }
        _ => {
            return Err(FeryError::Unsupported(
                "specify exactly one of --root or --profile".to_string(),
            ));
        }
    };

    let config = McpConfig {
        allow_write: args.allow_write,
        max_read_bytes: args.max_bytes,
        max_entries: args.max_entries,
        redact_reads: !args.no_redact,
        ..McpConfig::default()
    };

    let server = McpServer::new(backend, jail, profile_store, config);
    serve_stdio(&server)
        .await
        .map_err(|e| FeryError::backend("mcp-stdio", e.to_string()))
}
