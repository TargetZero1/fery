# Changelog

All notable changes to **Fery** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
