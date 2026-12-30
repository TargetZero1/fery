# Changelog

All notable changes to **Fery** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **Opt-in implicit FTPS (`fery-ftps`, CLI, desktop):** Enabled `suppaftp`'s zero-dependency `deprecated` feature, added `FtpsConfig::implicit_tls` (default `false`; explicit `AUTH TLS` + `PROT P` remains default), wired `options.implicit_tls` (`1`/`true`/`yes`/`on`) across CLI and desktop `connect_ftps`, explicitly sent `PBSZ 0` + `PROT P` after login, and added a loopback TLS-first mock test asserting `PBSZ 0`, `PROT P`, and `HandshakeKind::Resumed`.
- **CLI `fery sync --max-delete-size <SIZE>` (`fery-transfer`, `apps/cli`):** Added `SyncPlan::delete_bytes()` and a shared `parse_byte_size` helper (`B`, `K`/`KiB`, `M`/`MiB`, `G`/`GiB`, `T`/`TiB`; bare integer = `KiB`, matching `rclone --max-delete-size`). Warns on dry-run and aborts before any upload or delete when planned deletions exceed the byte cap (`0` strictly blocks even empty 0-byte deletions).

### Changed
- Refreshed `docs/bench_results.json`, `docs/images/fery-banner.png`, `docs/social.png`, `docs/speed.gif`, `README.md`, and `docs/LAUNCH.md` with live `v0.8.0` metrics (`9.73 MB` CLI binary, `4.48×` `parallel=8` speedup).

## [0.8.0] - 2026-12-30

### Added
- **MCP bounded `exclude` glob filters (`fery-mcp`, `docs/MCP.md`):** Added optional `exclude` arrays (max `32` patterns, max `128` chars each) to `fery_sync_diff` and `fery_sync_apply`, rejecting non-strings, empty strings, control characters, backslashes, and `..` segments while reusing `fery-transfer`'s linear-time DP glob matcher.
- **Desktop Sync Diff exclude globs and max-delete safety tripwire (`apps/desktop`):** Added comma/semicolon-separated **Exclude globs** and numeric **Max delete** inputs plus a **Rescan** button directly inside the **Sync Diff** modal (`sync_view.rs`, `app_tools.rs`, `app_keys.rs`). Reuses `fery-transfer`'s linear-time DP glob filter (preserving excluded destination files) and blocks `Apply Sync` with a clear banner whenever planned deletions exceed the configured cap or the cap input is invalid.

### Changed
- Refreshed `docs/bench.ps1` (records `version` in JSON and adds `Sync diff ... --exclude globs` + `Shell completions (powershell)` benchmarks) and updated `docs/bench_results.json`, `README.md`, and `docs/LAUNCH.md` with live `v0.7.0` metrics (`9.73 MB` CLI binary, `4.42×` `parallel=8` speedup).

## [0.7.0] - 2026-12-30

### Added
- **CLI `fery sync --max-delete` safety tripwire and `fery completions <shell>` (`apps/cli`):** Added `--max-delete <N>` to `fery sync` (aborts before any upload or delete when planned deletions exceed `N`, warns on dry-run) and added `fery completions <shell>` via `clap_complete 4.6` (`MIT OR Apache-2.0`) supporting `bash`, `zsh`, `fish`, `powershell`, and `elvish`.
- **CLI `fery sync --bandwidth` and pure-Rust `--exclude` glob filters (`fery-transfer`, `apps/cli`):** Added a linear-time, recursion-free DP glob matcher (`crates/fery-transfer/src/glob.rs`, zero new deps) supporting `*`, `?`, and `**` (`rclone`/`rsync` segment & anchored semantics). Excluded patterns are omitted from both source and destination during diff so `--delete` never removes excluded files. Extracted `apps/cli/src/commands/sync_cmd.rs` and added `--bandwidth <RATE>` + repeatable `--exclude <GLOB>` flags to `fery sync` with subprocess tests (`apps/cli/tests/sync_flags.rs`).
- **FTPS custom CA cert field in New Profile modal & Sync Diff bandwidth throttling:** Reused the protocol-specific field in New Connection Profile as `CA cert PEM (optional)` for `FTPS` (`options.ca_cert`, strict TLS remains always on) and added `SyncOptions::max_bytes_per_sec` so desktop **Sync Diff** honors the aggregate Settings bandwidth limit.

### Changed
- Refreshed `docs/bench.ps1` (fixed relative `-OutJson` resolution, updated `v0.6.0` fallback path, added `--bandwidth 4M --checkpoint` benchmark) and updated `docs/bench_results.json`, `README.md`, and `docs/LAUNCH.md` with live `v0.6.0` metrics (`9.63 MB` CLI binary noting the `suppaftp`/`rustls` delta).

## [0.6.0] - 2026-12-30

### Added
- **Pure-Rust explicit FTPS (`crates/fery-ftps`, CLI, desktop):** Added `FtpsBackend` (`suppaftp 13.1`, `tokio-rustls-ring`, `rustls-native-certs`) enforcing explicit `AUTH TLS` + `PROT P` with no plaintext downgrade, OS root store + optional custom CA PEM bundle (`options.ca_cert`), redacted password `Debug` output, deterministic `ClientSessionMemoryCache` for strict server data-channel TLS session reuse (`vsftpd` `require_ssl_reuse=YES`), `MLSD`/`LIST` parsing, and loopback mock `AUTH TLS` integration tests verifying `HandshakeKind::Resumed`. Wired `Protocol::Ftps` into `fery` CLI, desktop connection/Test Connection flow, and the New Profile modal protocol picker.
- **Desktop folder rename and transfer throttle/checkpoint controls (`apps/desktop`):** Extended `F2` inline rename to handle bounded directory trees (up to `500` files, `128 MiB`, depth `16`) using copy-and-verify-all-first before deleting sources bottom-up (refusing overwrites and self-descendant targets). Extracted `settings_view.rs` and added aggregate **Bandwidth limit** presets (`Unlimited`, `512 KiB/s`, `2 MiB/s`, `10 MiB/s`, `50 MiB/s`) and **Resumable checkpoints** toggle in Settings, wired directly into `TransferEngine`.
- **CLI bandwidth/checkpoint flags and MCP troubleshooting/tests (`apps/cli`, `docs/MCP.md`):** Added `--bandwidth <RATE>` (`B`, `K`/`KiB`, `M`/`MiB`, `G`/`GiB`; bare integer = `KiB/s`) and `--checkpoint <PATH>` to `fery cp`, subprocess tests for both flags plus MCP `-32022` / path-traversal / `--no-redact` error redaction, and a Windows/stdio troubleshooting section in `docs/MCP.md`.

## [0.5.0] - 2026-12-29

### Added
- **Hardened opt-in MCP server (`fery-mcp`, `fery mcp`):** Added dual-era (`2025-11-25` legacy + `2026-07-28` stateless) stdio JSON-RPC 2.0 server with read-only defaults, segment-boundary + symlink/dangling-symlink `PathJail`, pure-Rust secret redaction, bounded framing (`1 MiB` line, `256 KiB`–`1 MiB` read, `500`–`5000` list/diff, `64 MiB` copy), opt-in `--allow-write` tools (`fery_mkdir`, `fery_copy`, `fery_sync_apply` with `delete_extra` always false), `stderr` tracing isolation, end-to-end stdio subprocess tests, and setup docs (`docs/MCP.md`).
- **Desktop multi-select and batch operations (`apps/desktop`):** Added `Ctrl+Click` / `Cmd+Click` toggle, `Shift+Click` and `Shift+Up`/`Shift+Down` range selection with pinned anchor, `Ctrl+A` select all, `Escape` collapse, batch cross-pane drag-and-drop and copy, clickable header selection count pill (`N selected · size`), dynamic `Copy (N)` label, and batch delete confirmation summary with preview list and overflow count.
- **Keyboard-first navigation, breadcrumbs, and inline rename (`apps/desktop`):** Added clickable breadcrumb segments in pane headers, inline `Ctrl+L` path jump address bar, `Enter` opening Quick Look on files (folders navigate), and backend-agnostic `F2` inline file rename (copy + delete with `64 MiB` cap and no-overwrite check).
- **Bandwidth throttling and resumable checkpoints (`fery-transfer`):** Added shared async token-bucket `BandwidthLimiter` (`max_bytes_per_sec`) and atomic `TransferCheckpoint` (`checkpoint_path`) supporting crash-safe resume and automatic cleanup on completion.
- **Persistent Transfer History and New Profile Test Connection (`apps/desktop`):** Added atomic `<config_dir>/history.toml` storage (capped at 50 entries, no secrets) with a `History (N)` toggle and `Clear History` in the Transfers drawer, plus an inline-secret **Test Connection** button (10s timeout) in the New Connection Profile modal.
- **ADRs & launch docs (`docs/`):** Added `docs/adr/004-mcp-server-security.md`, `docs/adr/005-ftps-and-resumable-transfers.md`, `docs/LAUNCH.md`, and expanded `docs/bench.ps1` with stateless MCP round-trip, `parallel=1` vs `parallel=8` scaling, and `-OutJson` export.

### Changed
- Removed `.github/workflows/*` files; builds, checks, and releases run locally.
- Demo importer screenshot uses synthetic profiles only (no local config names).
- Updated `README.md` with current live benchmark numbers, honest limitations, comparison matrix, and `fery mcp` quick start.

## [0.3.0] - 2026-12-28

### Added
- **Google Cloud Storage & Azure Blob (`fery-core`, `fery-cloud`, CLI, desktop):** Added `Protocol::Gcs` and `Protocol::Azblob`, `gcs://` and `azblob://` URI parsing, OpenDAL `services-gcs` + `services-azblob` backends, and keychain/env credential wiring.
- **Visual folder-to-bucket delta sync diff (`fery-transfer`, CLI, desktop):** Added `SyncEngine::diff` and `SyncEngine::apply` (upload/update/skip/delete-extra with optional BLAKE3 content comparison), `fery sync <src> <dst> [--apply] [--delete] [--verify]`, and the desktop `Sync Diff` modal (`Ctrl+D`).
- **SSH command runner (`fery-sftp`, desktop):** Added `SftpBackend::exec_command_raw` reusing the active `russh` session (128 KiB output cap), default `StorageBackend::exec_command`, and the desktop `SSH Runner` modal (`Ctrl+Shift+T`).
- **Brand art, screenshots & benchmarks (`docs/`):** Added `docs/bench.ps1`, `docs/brand_assets.py` (`logo.png`, `wordmark.png`, `wordmark-light.png`, `social.png`, `speed.gif`), and `docs/capture_screenshots.py` with real DPI-aware GPUI desktop captures.
- **Windows local release build & NSIS installer:** Fixed NSIS absolute path handling and NTFS `Fery.exe` vs `fery-cli.exe` separation, added CLI `.zip` archive generation, set window titlebar to `Fery`, and added real `v0.3.0` SHA256 hashes to Scoop, Winget, and Chocolatey manifests.

### Fixed
- Full-width `uniform_list` row alignment with fixed `Size` and `Modified` columns in desktop panes.

## [0.2.0] - 2026-12-28

### Added
- **GPUI dual-pane desktop studio (`apps/desktop`, `fery-desktop`):** Side-by-side `Local` / `SFTP` / `S3` / `R2` / `B2` / `MinIO` / `WebDAV` browser built on GPUI `0.3.x` with `uniform_list` virtualization, sortable columns, Dark/Light theme, Settings modal (`Ctrl+,`), Command Palette (`Ctrl+K`) with keyboard navigation, live active-pane filter (`/` or `Ctrl+F`), confirm-before-delete, cross-pane drag-and-drop, and 1-click SSH/AWS/FileZilla onboarding importer (`Ctrl+I`).
- **Transfer pause, resume & cancel (`fery-core`, `fery-transfer`):** Added `FeryError::Cancelled`, `TransferControl`, `TransferEngine::copy_tree_with_control`, and live queue controls with a 48-sample throughput sparkline.
- **Native OS keychain (`fery-core`):** Added `KeychainStore` (`keyring 3.6.3`: Windows Credential Manager, macOS Keychain, Linux Secret Service with pure-Rust crypto) and wired `AuthRef::KeychainRef` across CLI and desktop backends for SFTP, WebDAV, and S3-compatible profiles.
- **Quick Look preview & remote Edit-on-Save (`apps/desktop`):** Bounded 256 KiB UTF-8/hex preview modal (`Space`), plus safe atomic temp staging, OS default-app launch, `notify` watcher debounce, and BLAKE3 change-checked auto-upload on save (`Ctrl+E`).
- **New Connection Profile modal (`Ctrl+N`):** Saves credentials straight to the OS keychain and writes only `AuthRef::KeychainRef` to `profiles.toml`.
- **Cross-OS packaging & release workflow:** Added `.github/workflows/release.yml` (SHA-pinned matrix for Windows, Linux, macOS arm64 + x64), build scripts (`scripts/build-windows.ps1`, `scripts/build-macos.sh`, `scripts/package-deb.sh`, `scripts/package-appimage.sh`), vector icon (`assets/fery.svg`), and package manifests for Scoop, NSIS, Winget, Chocolatey, Homebrew Cask, AUR, and Flatpak.

## [0.1.0-alpha.1] - 2026-12-27

### Added
- **Workspace & repository foundation:** Multi-crate Rust 2024 workspace with workspace-wide `unsafe_code = "forbid"`, tracked `Cargo.lock`, `deny.toml`, SHA-pinned cross-platform CI (`ubuntu-latest`, `macos-latest`, `windows-latest`), issue/PR templates, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, and MIT `LICENSE`.
- **Architecture Decision Records & Roadmap (`docs/`):**
  - `docs/ROADMAP.md` (incremental `v0.1.0-alpha` → `v1.0.0` plan)
  - `docs/adr/001-storage-and-ssh-engines.md`
  - `docs/adr/002-ui-framework-choice.md`
  - `docs/adr/003-concurrency-and-caching.md`
- **`fery-core`:** Domain models (`Protocol`, secret-free `AuthRef`, `RemoteProfile`, `Entry`, `TransferProgress`, `TransferSummary`), `FeryUri` parser (`local://`, `sftp://`, `s3://`, `r2://`, `b2://`, `minio://`, `webdav://`, `profile://`, plain paths), async `StorageBackend` trait, `sanitize_rel_path`, `write_atomic`, and atomic `ProfileStore`.
- **`fery-import`:** One-click dry-run-first importers with golden fixtures for `~/.ssh/config`, AWS `~/.aws/{config,credentials}` (including Cloudflare R2 / MinIO custom endpoints), and FileZilla `sitemanager.xml` (stripping embedded passwords with explicit warnings).
- **`fery-cloud`:** Apache OpenDAL backend (`fs`, `s3`/R2/B2/MinIO, `webdav`) with `moka` async TTL/LRU caching for `list`/`stat` and automatic invalidation on writes, mkdir, and deletes.
- **`fery-sftp`:** Pure-Rust `russh` + `russh-sftp` client with `TCP_NODELAY`, configurable keepalive, `HostKeyPolicy` (`Strict` / `AcceptNew`), key-file and password auth hooks, and graceful handling of unsupported `SETSTAT`/metadata updates.
- **`fery-transfer`:** Semaphore-bounded parallel transfer engine (`1..=64` concurrency), recursive directory planner, progress channel, optional BLAKE3 integrity verification, and atomic local destination writes.
- **`fery` CLI (`apps/cli`):** Subcommands for `import`, `profiles`, `ls`, `stat`, `mkdir`, `rm`, `cp`, and reproducible `bench`.
