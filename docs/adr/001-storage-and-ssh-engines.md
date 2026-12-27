# ADR 001: Pure-Rust Storage & SSH Engines (`opendal` + `russh`)

- **Status:** Accepted
- **Date:** 2026-12-27

## Context

Desktop file transfer incumbents fall into two painful camps:
- C/C++ tools (FileZilla, WinSCP) wrap `libssh2`/OpenSSL or wxWidgets, making cross-platform packaging, memory-safety guarantees, and modern S3/R2/WebDAV support brittle.
- JVM tools (Cyberduck) launch slowly and consume hundreds of megabytes of RAM at idle.

Fery targets a single compact binary with `unsafe_code = "forbid"` across Windows, macOS, and Linux, supporting both object storage (S3, Cloudflare R2, Backblaze B2, MinIO, WebDAV) and SSH/SFTP.

## Decision

1. Use **Apache OpenDAL (`opendal`)** for local filesystem (`services-fs`), S3-compatible object storage (`services-s3`), and WebDAV (`services-webdav`).
   - Enable *only* the exact service feature flags we ship to prevent binary bloat and slow builds.
   - Keep protocol-specific config behind `fery-cloud` implementing `fery_core::StorageBackend`.
2. Use **`russh` + `russh-sftp`** (with the `ring` crypto backend) for SSH/SFTP.
   - Avoids C `libssh2` / OpenSSL DLL build headaches on Windows MSVC.
   - Matches native C/Go throughput when `TCP_NODELAY` and bounded parallel operations are enabled.
3. Unify both engines under `fery_core::StorageBackend` so `fery-transfer`, `apps/cli`, and the future desktop UI remain protocol-agnostic.

## Consequences

- **Positive:** Zero C/OpenSSL runtime dependencies, workspace-wide `#![forbid(unsafe_code)]`, single crate for dozens of future cloud backends.
- **Negative:** OpenDAL and `russh` evolve quickly; we track `Cargo.lock` and isolate both behind narrow wrapper crates (`fery-cloud`, `fery-sftp`) so upgrades never leak into UI or CLI code.
