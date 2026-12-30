# Fery Roadmap

Fery ships incrementally with verified milestones rather than dumping an untested mega-release on Day 1.

## Phase 0 — Foundation, Engines & CLI (`v0.1.0-alpha`) *(Complete)*
- [x] Multi-crate Rust 2024 workspace with `unsafe_code = "forbid"`
- [x] Tracked `Cargo.lock` and `deny.toml` (local checks and releases; GitHub Actions disabled)
- [x] ADRs documenting storage/SSH stack, UI spike criteria, concurrency/caching, MCP security, and FTPS strategy
- [x] `fery-core`: models, secret-free `AuthRef`, `FeryUri` parser, `StorageBackend`, atomic writes, `ProfileStore`
- [x] `fery-import`: SSH config, AWS/R2/MinIO config, and FileZilla XML importers (with dummy golden fixtures)
- [x] `fery-cloud`: Apache OpenDAL (`fs`, `s3`/R2/B2/MinIO, `webdav`) + `moka` TTL/LRU caching
- [x] `fery-sftp`: pure-Rust `russh` + `russh-sftp` (`TCP_NODELAY`, `HostKeyPolicy`, safe `SETSTAT` handling)
- [x] `fery-transfer`: semaphore-bounded parallel transfers + BLAKE3 verification + progress stream
- [x] `fery` CLI (`import`, `profiles`, `ls`, `stat`, `mkdir`, `rm`, `cp`, `bench`)

## Phase 1 — Native UI Framework Spike (`v0.1.x`) *(Complete)*
- [x] Build a single throwaway dual-pane file-list benchmark in **GPUI** vs. **Iced**
- [x] Measure scrolling FPS on 100,000 synthetic entries, idle RAM, cold-start ms, and Windows build ergonomics
- [x] Lock the UI decision (`GPUI 0.3.x`) by updating `docs/adr/002-ui-framework-choice.md`

## Phase 2 — Dual-Pane Desktop Studio (`v0.2.0`) *(Complete)*
- [x] Local ↔ SFTP / S3 / R2 / MinIO side-by-side panes with keyboard navigation
- [x] Drag-and-drop queue with live throughput sparkline, pause/resume/retry
- [x] 1-click onboarding importer wizard (`~/.ssh/config`, FileZilla, `~/.aws`)
- [ ] First public Show HN / `r/rust` / `r/selfhosted` preview release

## Phase 3 — Power Workflows & OS Keychain (`v0.3.0`) *(Complete)*
- [x] Remote **Edit-on-Save** (watch local temp copy, upload atomically on save)
- [x] Remote Quick Look preview (text/JSON/Markdown/logs/hex header via bounded 256 KiB read)
- [x] Native OS keychain backend (`keyring`) resolving `AuthRef::KeychainRef`

## Phase 4 — Sync Diff, SSH Terminal & More Protocols (`v0.4.0`) *(Complete)*
- [x] Visual folder-to-bucket delta sync diff (size/mtime/BLAKE3 preview before apply)
- [x] SSH command runner modal reusing active `russh` session
- [x] Expand OpenDAL targets (GCS, Azure Blob)
- [x] Desktop multi-select, batch copy/delete, clickable breadcrumbs, `Ctrl+L` path jump, `F2` inline file and folder rename
- [x] Persistent Transfer History, New Profile **Test Connection**, bandwidth throttling, and resumable checkpoints
- [x] Pure-Rust FTPS (`crates/fery-ftps` via `suppaftp` + `tokio-rustls-ring`, see `docs/adr/005-ftps-and-resumable-transfers.md`)

## Phase 5 — Optional Hardened MCP Server (`v0.5.0`) *(Complete)*
- [x] Opt-in stdio JSON-RPC MCP server (`crates/fery-mcp`, `fery mcp`) for AI coding agents
- [x] Read-only by default, strict bucket/prefix path jail, bounded outputs, secret redaction, opt-in `--allow-write`

## Phase 6 — `v1.0.0` Production Packaging & Benchmarks
- [x] Packaging manifests & build scripts: Windows NSIS/Portable/Scoop/Winget/Chocolatey, macOS `.dmg` (arm64 + x64) + Homebrew Cask, Linux `.deb`/AppImage + AUR + Flatpak
- [x] Live Windows `v0.7.0` release hashes published to Scoop/Winget/Chocolatey manifests
- [x] Reproducible benchmark script (`docs/bench.ps1` with JSON export + MCP round-trip) and launch drafts (`docs/LAUNCH.md`)
