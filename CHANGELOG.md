# Changelog

All notable changes to **Fery** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
