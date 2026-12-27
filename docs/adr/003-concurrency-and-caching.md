# ADR 003: Concurrency, Caching & Safety Invariants

- **Status:** Accepted
- **Date:** 2026-12-27

## Context

Combining desktop SFTP/S3 browsing with async Rust introduces well-known production pitfalls:
- S3 `stat`/`readdir` storms when UI trees repeatedly inspect the same prefixes.
- TCP Nagle delays throttling interactive SFTP packet acknowledgments.
- Unbounded parallel transfers exhausting OS file-descriptor limits (notably macOS's low default limit).
- Clients failing entire uploads when S3-backed targets reject `SSH_FXP_SETSTAT` (`mtime`) updates.
- Interrupted transfers leaving corrupted or partial destination files, or crafted remote paths escaping the target directory.

## Decision

Enforce these invariants in core crates from Day 1:

1. **`TCP_NODELAY` on SFTP sockets:** Always configure `nodelay: true` in `russh::client::Config`.
2. **Async TTL/LRU metadata caching (`moka`):** Wrap OpenDAL `list` and `stat` operations in a bounded cache (default 10,000 entries, 5s TTL) with immediate key + parent-directory invalidation on `write_bytes`, `mkdir`, and `delete`.
3. **Semaphore-bounded parallelism:** Clamp transfer concurrency to `1..=64` via `tokio::sync::Semaphore` so recursive copies never exhaust OS file descriptors.
4. **Graceful `SETSTAT` handling:** Helper utilities in `fery-sftp` treat unsupported metadata/mtime updates on object-storage-backed SFTP servers as non-fatal warnings rather than aborting successful uploads.
5. **Path-traversal guard & atomic local writes:** Every relative path extracted from a remote source passes `fery_core::atomic::sanitize_rel_path`, and every local write uses `fery_core::atomic::write_atomic` (temp sibling file + atomic rename).
6. **Secret-free profiles:** `RemoteProfile` persists only `AuthRef` handles — never raw passwords or secret keys.

## Consequences

- **Positive:** Predictable memory, zero FD crashes, fast UI browsing, safe cross-platform local writes, and no plaintext password leaks in `profiles.toml`.
- **Negative:** Metadata cache TTL means external changes on a remote bucket may take up to 5 seconds to appear unless the caller invokes explicit invalidation/refresh.
