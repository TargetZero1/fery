//! `fery` — thin CLI frontend over Fery's pure-Rust transfer and importer crates.

mod commands;

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{Shell, generate};
use commands::{bench, fs, import, mcp, profiles, sync_cmd};
use fery_core::Result;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(
    name = "fery",
    version,
    about = "Pure-Rust, zero-adware SFTP, S3, R2 & cloud file transfer engine"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Import profiles from SSH config, AWS/R2 config, or FileZilla XML (dry-run by default)
    Import {
        #[arg(long, value_enum)]
        from: import::FromSource,
        #[arg(long)]
        path: Option<PathBuf>,
        #[arg(long)]
        apply: bool,
    },
    /// Manage saved connection profiles
    Profiles {
        #[command(subcommand)]
        action: profiles::ProfilesAction,
    },
    /// List entries at a local path or profile URI
    Ls { target: String },
    /// Inspect metadata for a single file or directory
    Stat { target: String },
    /// Create a directory at a local path or profile URI
    Mkdir { target: String },
    /// Delete a file or empty directory
    Rm { target: String },
    /// Copy a file or directory tree in parallel between two locations
    Cp {
        src: String,
        dst: String,
        #[arg(long, default_value_t = 8)]
        parallel: usize,
        #[arg(long)]
        verify: bool,
        /// Aggregate rate limit in bytes/sec (e.g. 512K, 2M, 1G; bare number = KiB/s)
        #[arg(long, value_name = "RATE")]
        bandwidth: Option<String>,
        /// Atomic JSON checkpoint file for resuming interrupted copies
        #[arg(long, value_name = "PATH")]
        checkpoint: Option<PathBuf>,
    },
    /// Diff two directories/buckets and optionally apply delta sync (dry-run by default)
    Sync {
        src: String,
        dst: String,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        delete: bool,
        #[arg(long)]
        verify: bool,
        #[arg(long, default_value_t = 8)]
        parallel: usize,
        /// Aggregate rate limit in bytes/sec (e.g. 512K, 2M, 1G; bare number = KiB/s)
        #[arg(long, value_name = "RATE")]
        bandwidth: Option<String>,
        /// Exclude relative paths or names matching a glob (repeatable, e.g. --exclude "*.log")
        #[arg(long = "exclude", value_name = "GLOB")]
        excludes: Vec<String>,
        /// Abort before applying if planned deletions exceed N
        #[arg(long, value_name = "N")]
        max_delete: Option<usize>,
        /// Abort before applying if planned deletions exceed SIZE (e.g. 0, 512K, 50M; bare number = KiB)
        #[arg(long, value_name = "SIZE")]
        max_delete_size: Option<String>,
    },
    /// Run a self-contained parallel transfer benchmark with BLAKE3 verification
    Bench {
        #[arg(long, default_value_t = 200)]
        files: usize,
        #[arg(long, default_value_t = 64)]
        size_kb: usize,
        #[arg(long, default_value_t = 8)]
        parallel: usize,
    },
    /// Run a hardened opt-in stdio MCP server jailed to a profile or local root
    Mcp(mcp::McpArgs),
    /// Generate shell completion scripts (bash, zsh, fish, powershell, elvish)
    Completions { shell: Shell },
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let is_mcp = matches!(cli.command, Commands::Mcp(_));
    if is_mcp {
        tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .with_target(false)
            .with_ansi(false)
            .with_writer(std::io::stderr)
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .with_target(false)
            .init();
    }

    let result: Result<()> = match cli.command {
        Commands::Import { from, path, apply } => import::run(from, path.as_deref(), apply),
        Commands::Profiles { action } => profiles::run(action),
        Commands::Ls { target } => fs::ls(&target).await,
        Commands::Stat { target } => fs::stat(&target).await,
        Commands::Mkdir { target } => fs::mkdir(&target).await,
        Commands::Rm { target } => fs::rm(&target).await,
        Commands::Cp {
            src,
            dst,
            parallel,
            verify,
            bandwidth,
            checkpoint,
        } => {
            fs::cp(
                &src,
                &dst,
                parallel,
                verify,
                bandwidth.as_deref(),
                checkpoint,
            )
            .await
        }
        Commands::Sync {
            src,
            dst,
            apply,
            delete,
            verify,
            parallel,
            bandwidth,
            excludes,
            max_delete,
            max_delete_size,
        } => {
            sync_cmd::run(
                &src,
                &dst,
                apply,
                delete,
                verify,
                parallel,
                bandwidth.as_deref(),
                excludes,
                max_delete,
                max_delete_size.as_deref(),
            )
            .await
        }
        Commands::Bench {
            files,
            size_kb,
            parallel,
        } => bench::run(files, size_kb, parallel).await,
        Commands::Mcp(args) => mcp::run(args).await,
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            generate(shell, &mut cmd, "fery", &mut std::io::stdout());
            Ok(())
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
