# ADR 005: FTPS Engine Strategy & Resumable / Throttled Transfers

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

`Protocol::Ftps` exists in `fery-core`, and legacy hosts (shared hosting, broadcast ingest, banking/ERP appliances) still mandate **explicit FTPS (`AUTH TLS`)**. At the same time, real-world large transfers over constrained links benefit from **aggregate bandwidth throttling** and **crash-safe resumable checkpoints** directly inside `crates/fery-transfer`.

### FTPS Research Findings

1. **Data-channel TLS session reuse is mandatory on strict servers:**
   - Enterprise `vsftpd` (`require_ssl_reuse=YES`) and hardened `Pure-FTPd` reject `LIST`/`RETR`/`STOR` data connections unless the data socket resumes the control channel's TLS session ID/ticket (`"SSL session of data connection not resumed"`).
   - `native-tls` wraps OS backends (SChannel on Windows, SecureTransport on macOS), which historically fail or behave inconsistently when sharing client TLS session caches across secondary out-of-band sockets.
   - `rustls` provides deterministic pure-Rust client-side session resumption caches across control and data sockets.
2. **Crate choice (`suppaftp`):**
   - `suppaftp` (dual-licensed **MIT OR Apache-2.0**, compliant with `deny.toml`) supports async `tokio` runtimes and pluggable TLS backends (`tokio-rustls-ring`, `tokio-rustls-aws-lc-rs`, `native-tls`).
   - `suppaftp`'s own protocol code avoids `unsafe`; low-level crypto sits inside `ring` (already present in `Cargo.lock` at `0.17.14` via `russh`) or `aws-lc-rs`.
   - Choosing **`tokio-rustls-ring`** over `tokio-rustls-aws-lc-rs` reuses `ring 0.17.14` already locked in **Fery**, avoiding duplicate crypto libraries and Windows CMake/NASM build requirements.
3. **Why not add `suppaftp` in this cycle?**
   - `suppaftp` + `rustls` + `tokio-rustls` + `webpki-roots` introduces a significant new transitive dependency graph and requires a dedicated integration test harness (self-signed cert + mock `AUTH TLS` server enforcing session resumption) plus careful `deny.toml` audit.
   - Documenting the decision here lets us keep **Cycle 6** zero-drift on `Cargo.lock` while shipping **bandwidth throttling** and **resumable transfer checkpoints** immediately inside `fery-transfer`, then build `crates/fery-ftps` cleanly in a dedicated follow-up slice.

## Decision

1. **Future `crates/fery-ftps` architecture (planned):**
   - Use `suppaftp` with `features = ["tokio", "tokio-rustls-ring"]` behind `unsafe_code = "forbid"`.
   - Enforce explicit FTPS (`AUTH TLS` + `PROT P`) by default; never silently downgrade to plaintext FTP.
   - Reuse the `rustls` `ClientConfig` session store across control and data connections so `vsftpd` `require_ssl_reuse=YES` passes out of the box.
   - Support OS/custom root CAs and optional strict host verification (matching `fery-sftp`'s strict default).
   - Store passwords exclusively via `AuthRef::EnvVar` or `AuthRef::KeychainRef` (never plaintext in `profiles.toml`).
2. **Ship now in `crates/fery-transfer` (zero new external crates):**
   - **Aggregate token-bucket `BandwidthLimiter` (`src/throttle.rs`):** Shared across all concurrent worker tasks via `Arc`. Configured by `TransferOptions::max_bytes_per_sec: Option<u64>`. Refills continuously with a burst cap (`max(rate / 4, 64 KiB)`), loops on acquisitions larger than burst so large files never deadlock, and checks `TransferControl` cancellation while waiting.
   - **Crash-safe `TransferCheckpoint` (`src/checkpoint.rs`):** Optional JSON checkpoint persisted atomically via `fery_core::write_atomic`. Configured by `TransferOptions::checkpoint_path: Option<PathBuf>`. Tracks completed `dst_path -> { size, blake3 }`, skips matching already-completed files on resume, removes the checkpoint when a transfer completes cleanly, and preserves it on cancellation or failure.

## Consequences

- **Positive:** Immediate rate limiting and resume support across every existing backend (Local, SFTP, S3, R2, B2, MinIO, GCS, Azblob, WebDAV) with zero `Cargo.lock` bloat, zero `unsafe`, and full test coverage. Clears a verified, `deny.toml`-aligned path for `crates/fery-ftps`.
- **Negative:** Native `Protocol::Ftps` connections remain explicitly unsupported until `crates/fery-ftps` is scaffolded with real TLS session-reuse tests.

## References

- `suppaftp` crate & async `rustls` docs: <https://docs.rs/suppaftp>
- `suppaftp` TLS session reuse discussion (`vsftpd` `require_ssl_reuse`): <https://github.com/veeso/suppaftp>
- `aws-lc-rs` vs `ring` comparison: <https://crates.io/crates/aws-lc-rs>

## Addendum — Implicit FTPS (`port 990`) Evaluation (2026-12-30)

- Inspected the locked `suppaftp 13.1.0` crate directly:
  - Feature `deprecated = []` adds **zero** extra crates to `Cargo.lock` and unlocks `AsyncRustlsFtpStream::connect_secure_implicit_with_stream` (connecting TLS immediately on the socket before greeting, then reusing the shared `rustls` `ClientSessionMemoryCache(64)` across data channels).
  - Per RFC 4217, implicit FTPS remains deprecated in favor of explicit `AUTH TLS`, so **Fery** will keep explicit FTPS as the default and add implicit FTPS strictly as an opt-in mode (`FtpsConfig::implicit_tls: bool`, defaulting to `false`, auto-enabled when `options.implicit_tls = "true"` or `port == 990` only when explicitly requested).
  - Planned implementation slice (Cycle 26): enable `suppaftp` `"deprecated"` feature in `crates/fery-ftps/Cargo.toml`, add `FtpsConfig::implicit_tls`, wire `options.implicit_tls` in CLI + desktop `connect_ftps`, and add a loopback TLS-first mock test asserting `HandshakeKind::Resumed`.
