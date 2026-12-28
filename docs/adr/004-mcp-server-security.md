# ADR 004: Hardened Opt-In MCP Server (`crates/fery-mcp`)

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

Phase 5 of **Fery** adds an **opt-in** stdio Model Context Protocol (MCP) server (`fery mcp`) so AI coding agents can safely inspect remote buckets/SFTP trees and preview sync deltas without shell-scripting credentials or exposing a broad host filesystem.

Real-world security research highlights four recurring failure modes in storage/filesystem MCP servers:
1. **Colliding path-prefix bypass (`CVE-2025-53110`):** Naive string prefix checks allow `/allowed_dir_secrets` when the allowed root is `/allowed_dir`.
2. **Symlink & dangling-symlink escape (`CVE-2025-53109`, `CVE-2026-79534`):** Validating paths before resolving symlinks lets links inside the sandbox read or write outside it.
3. **Indirect prompt injection & confused-deputy writes:** Untrusted file contents returned to an LLM can instruct it to invoke destructive write/delete tools unless tools are read-only by default and explicitly gated.
4. **Protocol/framing & secret leakage:** Logging onto `stdout` corrupts stdio JSON-RPC framing; verbose backend errors or file reads can leak AWS/R2 keys, Bearer tokens, or PEM private keys into LLM context; unbounded listings/reads trigger context exhaustion.

Additionally, the MCP ecosystem currently spans two protocol eras:
- **Legacy (`2025-11-25` and earlier):** Connection-scoped `initialize` -> `notifications/initialized` handshake.
- **Modern (`2026-07-28`):** Stateless, self-contained requests carrying protocol version/capabilities in `params._meta`, returning JSON-RPC error `-32022` (`UnsupportedProtocolVersionError`) with `supported: [...]` on mismatch.

## Decision

1. **Build a lean custom stdio JSON-RPC 2.0 crate (`crates/fery-mcp`) instead of depending on `rmcp`.**
   - `rmcp` is the official Rust SDK and excels for full-featured servers (resources, prompts, sampling, HTTP/SSE auth). However, it pulls in a heavy transitive tree (`schemars`, procedural macros, transport/auth layers) that inflates compile time, binary size, and supply-chain audit surface against `deny.toml` and `unsafe_code = "forbid"`.
   - **Fery** only needs a small, auditable, strictly newline-delimited **stdio** tool server wrapping existing `fery-core` / `fery-transfer` primitives. Implementing JSON-RPC 2.0 framing directly on `tokio::io::{stdin, stdout}` with `serde_json` keeps zero extra heavyweight dependencies, total control over line-size caps and `stdout` purity, and full compliance with `#![forbid(unsafe_code)]`.
2. **Support dual-era MCP stdio negotiation:**
   - Accept legacy `initialize` (echoing `"2025-11-25"` or negotiated supported version), `notifications/initialized`, and `ping`.
   - Also accept stateless `2026-07-28` `tools/list` and `tools/call` requests without requiring a prior `initialize` call.
   - Return JSON-RPC `-32022` (`UnsupportedProtocolVersionError`) with `supported: ["2025-11-25", "2026-07-28"]` when an explicit `_meta` or `initialize` requests an unsupported version.
   - Separate protocol errors (JSON-RPC `error`: `-32700`, `-32600`, `-32601`, `-32602`, `-32022`) from tool execution errors (normal `result` with `isError: true` and redacted message so agents can self-correct).
3. **Hardened security invariants (non-negotiable defaults):**
   - **Read-only by default:** Write tools (`fery_mkdir`, `fery_copy`, `fery_sync_apply`) are neither listed nor callable unless the user explicitly passes `--allow-write`. No remote recursive delete tool is exposed over MCP in v1.
   - **Strict `PathJail` (defeating `CVE-2025-53110` / `CVE-2025-53109` / `CVE-2026-79534`):**
     - Reject NUL bytes, ASCII control chars, backslashes in remote paths, drive-letter prefixes, leading `/` escapes, and `..` / `.` traversal segments on raw inputs.
     - Enforce **segment-boundary** prefix checks (never raw `str::starts_with`), so `/data/app` never permits `/data/app_secrets`.
     - On local filesystem targets, canonicalize the jail root and target (or nearest existing ancestor for create paths) and verify `canonical_target.starts_with(&canonical_root)` using `std::path::Path::starts_with` (component-wise). Reject symlinks whose target escapes the jail, including dangling symlinks.
   - **Bounded I/O & framing:**
     - Cap incoming stdio request lines (default `1 MiB`) to prevent OOM DoS.
     - Cap `fery_read_text` output (default `256 KiB`, configurable via `--max-bytes`, hard ceiling `1 MiB`).
     - Cap `fery_list` and `fery_sync_diff` entries (default `500` entries with `truncated: true` marker).
     - Keep all `tracing` / diagnostic logs strictly on `stderr`; `stdout` emits only single-line JSON-RPC objects without embedded newlines.
   - **Secret redaction:**
     - Scrub AWS/R2 access keys (`AKIA...`, `ASIA...`), PEM private key blocks, `Bearer ` / JWT tokens, URL userinfo credentials (`scheme://user:pass@host`), and generic `password=`/`secret=`/`token=` assignments from tool error messages and (enabled by default, toggleable only with explicit flag) `fery_read_text` outputs.
     - `fery_profiles` emits only non-secret metadata (`name`, `protocol`, `host`, `port`, `bucket`, `prefix`, `auth_kind`); never prints `AuthRef` keychain secrets or raw tokens.
4. **Minimal tool catalog with MCP `ToolAnnotations`:**
   - Note: Clients must still treat annotations as hints and keep human-in-the-loop confirmation for mutations.

| Tool | Gated | `readOnlyHint` | `destructiveHint` | `idempotentHint` | Purpose |
| --- | --- | :---: | :---: | :---: | --- |
| `fery_profiles` | Always | `true` | `false` | `true` | List configured profile metadata (secret-free) |
| `fery_list` | Always | `true` | `false` | `true` | List entries within jailed root/prefix (capped) |
| `fery_stat` | Always | `true` | `false` | `true` | Inspect single entry metadata inside jail |
| `fery_read_text` | Always | `true` | `false` | `true` | Bounded UTF-8 preview inside jail (secret-redacted) |
| `fery_sync_diff` | Always | `true` | `false` | `true` | Dry-run delta sync preview between jailed paths |
| `fery_mkdir` | `--allow-write` | `false` | `false` | `true` | Create directory inside jailed root/prefix |
| `fery_copy` | `--allow-write` | `false` | `true` | `false` | Copy file/prefix within jailed root/prefix |
| `fery_sync_apply` | `--allow-write` | `false` | `true` | `true` | Apply delta sync (no delete-extra unless explicitly enabled) |

## Verification Plan

- **Cycle 2 (`crates/fery-mcp` core):**
  - Unit tests for `PathJail`: `..` traversal, colliding prefix (`app` vs `app_secrets`), backslashes, NUL/control chars, symlink escape, dangling symlink escape.
  - Unit tests for secret redactor: AWS/R2 key IDs, PEM private keys, Bearer/JWT tokens, URL userinfo, generic `secret=`/`password=`.
  - Protocol tests: legacy `initialize` + `notifications/initialized`, stateless `2026-07-28` calls, unsupported version `-32022`, `isError: true` on tool failure, read-only rejection of write tools.
- **Cycle 3 (`fery mcp` CLI integration):**
  - Spawn `fery mcp --root <temp>` as a child process over piped `stdin`/`stdout`/`stderr`.
  - Assert every `stdout` line parses as valid JSON-RPC 2.0, zero log leakage on `stdout`, `--allow-write` gating works end-to-end, and write tools reject paths outside `--prefix`.

## Consequences

- **Positive:** Tiny dependency footprint, zero `unsafe`, strong defense-in-depth against real MCP CVEs, works across both legacy (`2025-11-25`) and stateless (`2026-07-28`) clients, and reuses `fery-core` + `fery-transfer` directly.
- **Negative:** We own manual JSON Schema definitions and protocol dispatch inside `crates/fery-mcp`, so we must add explicit schema/round-trip tests and track future MCP spec revisions.

## References

- Model Context Protocol Specification (`2025-11-25` & `2026-07-28`): <https://modelcontextprotocol.io/specification>
- `CVE-2025-53109` (MCP filesystem symlink bypass): <https://cve.org/CVERecord?id=CVE-2025-53109>
- `CVE-2025-53110` (MCP filesystem colliding prefix bypass): <https://github.com/modelcontextprotocol/servers/security/advisories>
- `rmcp` crate docs: <https://docs.rs/rmcp>
