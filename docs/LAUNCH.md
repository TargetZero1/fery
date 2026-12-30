# Fery Launch Kit

Plain, honest launch drafts for Show HN, `r/rust`, and `r/selfhosted`. Review and swap the release link tag right after publishing the next milestone release.

## Pre-launch checklist

- Confirm `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, and `cargo test --locked --workspace` pass.
- Confirm the latest GitHub Release has Windows installer, portable exe, CLI zip, and `SHA256SUMS.txt`.
- Confirm all screenshots in `docs/images/` show synthetic profiles only.
- Stay active in comments for the first 2 hours to answer technical and security questions directly.

---

## Show HN

**Title:**
`Show HN: Fery - Pure-Rust SFTP, S3, R2, and cloud file manager built on GPUI`

**Comment:**
Hi HN, I built **Fery** because I wanted a clean, MIT-licensed dual-pane file manager that handles SFTP and object storage (S3, Cloudflare R2, Backblaze B2, MinIO, GCS, Azure Blob, WebDAV) without ad-bundled installers, paid Pro tiers for S3, or JVM memory overhead.

What it includes:
- Native GPUI `0.3.x` desktop app (`~204 ms` warm start, `~98 MB` RAM with 200k rows loaded in our Phase 1 spike).
- Workspace-wide `unsafe_code = "forbid"` across 9 Rust 2024 crates (`fery-core`, `fery-import`, `fery-cloud`, `fery-sftp`, `fery-ftps`, `fery-transfer`, `fery-mcp`, `fery-cli`, `fery-desktop`).
- Zero plaintext passwords on disk: profiles keep only `AuthRef` handles (SSH key paths, env vars, or native OS keychain via `keyring`), and FileZilla XML imports strip embedded `<Pass>` tags with a warning.
- Dual-pane multi-select, batch drag/copy/delete, clickable breadcrumbs, `Ctrl+L` path jump, `F2` inline file and folder rename, delta sync diff (`Ctrl+D`) with exclude globs and a max-delete safety cap, Quick Look (`Space`/`Enter`), Edit-on-Save (`Ctrl+E`), SSH command runner (`Ctrl+Shift+T`), persistent transfer history, and a New Profile "Test Connection" button.
- An optional hardened stdio MCP server (`fery mcp`) for coding agents: read-only by default, requires `--root` or `--profile`, enforces segment-boundary and symlink/dangling-symlink `PathJail`, bounded `exclude` globs, scrubs common secrets, caps output sizes, and never exposes a delete tool.

Reproducible CLI benchmarks on Windows x64 (`v0.8.0` `fery.exe`, 9.73 MB, median of 3 runs via `docs/bench.ps1`):
- `fery completions powershell`: 15.8 ms
- `fery mcp` stateless `tools/list` round-trip: 24.5 ms
- `fery sync` diff (50 vs 10 files, BLAKE3): 53.1 ms (46.6 ms with `--exclude` globs)
- `fery cp` 50x64 KiB `parallel=8`: 132.2 ms (583.6 ms with `--bandwidth 4M --checkpoint`)
- `fery bench` 200x64 KiB BLAKE3: 3,197.8 ms (`parallel=1`) vs 713.6 ms (`parallel=8`)

What it does not do yet:
- Implicit FTPS (port 990) is opt-in (`options.implicit_tls = "true"`); explicit FTPS (`AUTH TLS` + `PROT P`) stays the default via `suppaftp` + `tokio-rustls-ring` with TLS session reuse.
- Prebuilt releases are Windows x64 only for now; macOS and Linux users build from source via `scripts/`.
- On Windows, the native titlebar follows the OS theme rather than Fery's Light/Dark toggle because GPUI `0.3.0` does not expose a safe override under `unsafe_code = "forbid"`.

Repo: https://github.com/TargetZero1/fery
Benchmarks: `docs/bench.ps1` / `docs/bench_results.json`
MCP docs: `docs/MCP.md`

Happy to answer questions about GPUI, OpenDAL, `russh`, or the MCP sandboxing details.

---

## `r/rust`

**Title:**
`Fery: MIT-licensed dual-pane SFTP/S3/R2/GCS/Azure file manager in pure safe Rust (GPUI 0.3 + OpenDAL + russh + hardened MCP)`

**Body:**
Sharing **Fery**, a multi-crate Rust 2024 project (`unsafe_code = "forbid"` workspace-wide) combining a native GPUI desktop client, a 9.73 MB CLI, and an opt-in stdio MCP server.

Architecture (`9` crates):
- `fery-core`: domain types, `FeryUri` parser, `StorageBackend` trait, atomic writes, `ProfileStore`, and `keyring` OS keychain wrapper.
- `fery-cloud`: Apache OpenDAL (`fs`, `s3`/R2/B2/MinIO, `gcs`, `azblob`, `webdav`) with `moka` TTL/LRU metadata caching.
- `fery-sftp`: pure-Rust `russh` + `russh-sftp` with strict host key checks and one-shot SSH command execution reusing the active session.
- `fery-ftps`: pure-Rust explicit FTPS (`AUTH TLS` + `PROT P`) via `suppaftp` + `tokio-rustls-ring` (`rustls-native-certs` + shared session cache for `vsftpd` `require_ssl_reuse`).
- `fery-transfer`: semaphore-bounded parallel transfers (`1..=64`), BLAKE3 verification, delta sync planner, shared token-bucket `BandwidthLimiter`, and atomic `TransferCheckpoint` resume state.
- `fery-import`: dry-run-first parsers for `~/.ssh/config`, `~/.aws/{config,credentials}`, and FileZilla `sitemanager.xml` (strips embedded passwords).
- `fery-mcp`: small custom stdio JSON-RPC 2.0 server supporting both `2025-11-25` and stateless `2026-07-28`, written without pulling in heavy macro/schema SDK trees.
- `apps/cli` (`fery`) and `apps/desktop` (`fery-desktop` on GPUI `0.3.0`).

Interesting Rust/GPUI details we hit along the way:
- **GPUI vs Iced spike (`docs/adr/002-ui-framework-choice.md`):** On 100k x 2 synthetic rows, GPUI started in 204 ms vs 1,109 ms, used 98.4 MB vs 244.5 MB working set, and kept 144 Hz frame times at 7.94 ms vs 15.88 ms.
- **Rust 2024 RPIT:** Extracting our virtualized `uniform_list` row builder into `pane_row.rs` required `-> impl IntoElement + use<>` so the returned element didn't capture `&mut Context` inside `FnMut`.
- **No-`unsafe` Windows titlebar:** Checked `gpui_platform_windows-0.3.0` and confirmed `DWMWA_USE_IMMERSIVE_DARK_MODE` is only set on OS `ImmersiveColorSet` events, so we stayed with the native frame instead of dropping `forbid(unsafe_code)`.
- **MCP security:** Defending against colliding-prefix (`CVE-2025-53110`) and symlink/dangling-symlink (`CVE-2025-53109`) escapes with component-wise `PathJail`, plus routing `tracing_subscriber` strictly to `stderr` so `RUST_LOG` never corrupts `stdout` JSON-RPC framing.

Current limitations: implicit FTPS (port 990) is opt-in via `options.implicit_tls = "true"` (explicit `AUTH TLS` + `PROT P` is default), and prebuilt installers are Windows x64 only for now.

Code & reproducible benchmarks: https://github.com/TargetZero1/fery
Feedback and code review on the crate boundaries, `PathJail`, or transfer engine are very welcome.

---

## `r/selfhosted`

**Title:**
`Fery: open-source, zero-adware desktop + CLI client for SFTP, MinIO, R2, S3, and WebDAV (with read-only-by-default MCP)`

**Body:**
If you manage MinIO, Cloudflare R2, Backblaze B2, WebDAV (Nextcloud/ownCloud), or SFTP servers and want a lightweight desktop client without ads or JVM RAM bloat, I built **Fery** (MIT licensed, pure Rust).

Why it might fit a homelab workflow:
- **Zero plaintext secrets on disk:** Profiles store only references (SSH key paths, env var names, or OS keychain entries). Importing from FileZilla strips embedded passwords automatically and warns you.
- **Delta sync diff before applying:** Preview `+upload`, `~update`, `=skip`, and `-delete` between local folders and buckets/SFTP trees with optional BLAKE3 hashing before copying a byte.
- **Single 9.73 MB CLI binary + native GUI:** Same core handles `fery ls`, `fery cp` (with `--bandwidth`/`--checkpoint`), `fery sync` (with `--bandwidth`/`--exclude`/`--max-delete`), `fery completions`, `fery bench`, and an optional `fery mcp` server.
- **Safe defaults for homelab agents:** `fery mcp` refuses to start without an explicit `--root` or `--profile`, stays read-only unless you pass `--allow-write`, never exposes a delete tool, jails paths against `..` and escaping symlinks, and scrubs common secrets (`AKIA`/`ASIA`, PEM keys, JWTs, `Bearer`, URL userinfo, `password=`).
- **No telemetry, no account, no cloud relay:** Everything talks directly from your machine to your servers.

Limitations right now:
- Prebuilt binaries are Windows x64 (Scoop or direct installer/portable zip). macOS and Linux users build from source with the included scripts.
- Implicit FTPS (port 990) is opt-in via `options.implicit_tls = "true"` (SFTP, explicit FTPS `AUTH TLS`, S3, R2, B2, MinIO, GCS, Azure Blob, and WebDAV are live by default).

GitHub: https://github.com/TargetZero1/fery
MCP setup guide (Claude Desktop, Cursor, Windsurf, VS Code, Claude Code): `docs/MCP.md`
