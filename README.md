<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/TargetZero1/fery/main/docs/wordmark.png">
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/TargetZero1/fery/main/docs/wordmark-light.png">
    <img src="https://raw.githubusercontent.com/TargetZero1/fery/main/docs/wordmark.png" alt="Fery logo" width="760">
  </picture>
</p>

<p align="center"><b>Pure-Rust, zero-adware SFTP, S3, Cloudflare R2, GCS, Azure Blob &amp; WebDAV dual-pane transfer studio and CLI.</b></p>

<p align="center">
  <a href="https://github.com/TargetZero1/fery/releases/latest"><img src="https://img.shields.io/github/v/release/TargetZero1/fery?color=3b82f6&amp;label=release" alt="Release"></a>
  <img src="https://img.shields.io/badge/unsafe_code-forbid-34d399" alt="forbid unsafe_code">
  <img src="https://img.shields.io/badge/GPUI-204%20ms%20start-38bdf8" alt="204 ms cold start">
  <img src="https://img.shields.io/badge/Rust-2024%20Edition-e05a3a" alt="Rust 2024">
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT License">
</p>

<p align="center">
  <a href="#why-i-built-it">Why Fery</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#speed-and-footprint">Benchmarks</a> ·
  <a href="#install">Install</a> ·
  <a href="#cli-quick-start">CLI</a> ·
  <a href="#security-and-trust">Security</a> ·
  <a href="#building-from-source">Build</a>
</p>

<p align="center">
  Windows Scoop <code>scoop bucket add fery https://github.com/TargetZero1/fery &amp;&amp; scoop install fery/fery</code><br>
  Download the Windows installer, portable app, or CLI from <a href="https://github.com/TargetZero1/fery/releases/latest"><b>the latest GitHub release</b></a>
</p>

<br>

<p align="center">
  <img src="https://raw.githubusercontent.com/TargetZero1/fery/main/docs/images/fery-studio-dark.png" alt="Fery dual-pane GPUI desktop studio in dark mode" width="100%">
  <br>
  <sub>Native GPUI dual-pane browser with sidebar profiles, live throughput sparkline, BLAKE3 verification, and zero WebView overhead.</sub>
</p>

---

<table>
<tr>
<td width="33%" valign="top">

### Fast native UI, zero bloat
Built on **GPUI `0.3.x`** (not Electron, not Tauri WebView, not JVM). Launches in **~204 ms** warm, idles at **~98 MB RAM** holding **100,000 × 2** entries, and scrolls locked at **144 FPS** with zero dropped frames.

</td>
<td width="33%" valign="top">

### One safe core, every protocol
`fery-core` + Apache OpenDAL + `russh` + `suppaftp`/`rustls` power **Local, SFTP, FTPS (explicit `AUTH TLS` and opt-in implicit TLS), S3, Cloudflare R2, Backblaze B2, MinIO, Google Cloud Storage, Azure Blob, and WebDAV** with workspace-wide `unsafe_code = "forbid"`.

</td>
<td width="33%" valign="top">

### Zero plaintext secrets on disk
Profiles save only `AuthRef` handles (SSH key paths, agent, AWS profile names, env vars, or native OS keychain via `keyring`). FileZilla `<Pass>` tags are stripped on import with an explicit warning.

</td>
</tr>
</table>

---

## Why I built it

FileZilla still ships ad-bundled Windows installers and paywalls S3 behind Pro. Cyberduck drags a JVM around and takes hundreds of megabytes of RAM at idle. WinSCP is Windows-only, and Transmit is macOS-only.

**Fery** is a clean, MIT-licensed alternative written in pure safe Rust:
- **Dual-pane studio (`fery-desktop`):** Side-by-side browsing with `uniform_list` virtualization, multi-select (`Ctrl+Click`, `Shift+Click`, `Ctrl+A`), batch drag/copy/delete with confirmation summaries, clickable breadcrumbs, `Ctrl+L` path jump, `F2` inline file and folder rename, persistent Transfer History, drag-and-drop queue with pause/resume/cancel/retry, sortable columns, live filter (`/` or `Ctrl+F`), Dark/Light themes, Command Palette (`Ctrl+K`), Settings (`Ctrl+,`), and **Test Connection** in the New Profile modal.
- **Visual delta sync diff (`Ctrl+D`):** Compare folder-to-bucket trees (`+upload`, `~update`, `=skip`, `-delete`), optionally BLAKE3-verified, with exclude globs, a `max-delete` safety tripwire, and parallel apply with rate limiting and resumable checkpoints in `fery-transfer`.
- **Quick Look preview (`Space` / `Enter`) & Edit-on-Save (`Ctrl+E`):** Preview text/code/logs or binary hex headers up to 256 KiB; edit remote files in your default app with atomic temp staging and auto-upload on save.
- **SSH command runner (`Ctrl+Shift+T`):** Reuse the active `russh` session to run one-shot shell commands with bounded output capture.
- **Hardened opt-in MCP server (`fery mcp`):** Dual-era (`2025-11-25` and stateless `2026-07-28`) stdio JSON-RPC server that stays read-only by default with path jailing, secret redaction, and bounded outputs. See [`docs/MCP.md`](docs/MCP.md).
- **1-click onboarding importer (`Ctrl+I`):** Dry-run-first import from `~/.ssh/config`, `~/.aws/{config,credentials}` (including R2 & MinIO endpoints), and FileZilla `sitemanager.xml`.

### How Fery compares

| Client | License / Price | Platforms | Cloud storage (S3/R2/GCS/Azure) | Stack |
| :--- | :--- | :--- | :--- | :--- |
| **Fery** | MIT (free, zero ads) | Windows (live); macOS/Linux build scripts | Built-in | Pure Rust + GPUI |
| FileZilla / Pro | GPL (ad-bundled installer) / ~EUR 12.99/yr Pro | Win / macOS / Linux | Pro only | C++ / wxWidgets |
| Cyberduck | GPL / donationware (~$10 key) | Win / macOS | Built-in | Java / JVM (~300 MB–1 GB+ RAM) |
| WinSCP | GPL (free) | Windows only | Limited / plugins | C++ (native Win32) |
| Transmit | Paid (~$45+) | macOS only | Built-in | Cocoa / Swift |

### Current limitations

- **Implicit FTPS (port 990)** is opt-in via profile option `implicit_tls = "true"`; explicit FTPS (`AUTH TLS` + `PROT P`) stays the default with TLS session reuse.
- **Prebuilt binaries** currently cover Windows x64; macOS and Linux users build from source with the scripts in `scripts/`.
- **Native Windows titlebar** follows the OS Light/Dark mode (GPUI `0.3.0` does not expose a safe public override under `unsafe_code = "forbid"`).

---

## Screenshots

Every screenshot is captured straight from the compiled **Fery** GPUI desktop binary (`docs/capture_screenshots.py`).

<table>
<tr>
<td width="50%"><img src="https://raw.githubusercontent.com/TargetZero1/fery/main/docs/images/fery-studio-light.png" alt="Fery light theme dual-pane workspace"></td>
<td width="50%"><img src="https://raw.githubusercontent.com/TargetZero1/fery/main/docs/images/fery-sync.png" alt="Fery visual folder-to-bucket sync diff modal"></td>
</tr>
<tr>
<td align="center"><sub>Light theme with synced panes and throughput sparkline.</sub></td>
<td align="center"><sub>Visual delta sync diff showing upload, update, skip, and delete actions.</sub></td>
</tr>
</table>

<p align="center">
  <img src="https://raw.githubusercontent.com/TargetZero1/fery/main/docs/images/fery-importer.png" alt="Fery onboarding importer discovering SSH, AWS, and FileZilla profiles" width="82%">
  <br>
  <sub>Onboarding importer previewing discovered configs and flagging stripped FileZilla passwords.</sub>
</p>

---

## Speed and footprint

Measured end-to-end (full process spawn + disk I/O, median of 3 runs) on Windows x64 (`v0.8.0` `--release`, `fery.exe` **9.73 MB**, `+4 KB` vs `v0.7.0`) via [`docs/bench.ps1`](docs/bench.ps1) (raw output in [`docs/bench_results.json`](docs/bench_results.json)):

<p align="center">
  <img src="https://raw.githubusercontent.com/TargetZero1/fery/main/docs/speed.gif" alt="Animated Fery CLI benchmark chart" width="100%">
</p>

| Operation | Median (ms) | Runs (ms) |
| :--- | :---: | :---: |
| Shell completions (`powershell`) | **15.8 ms** | 15.6, 18.2, 15.8 |
| Import SSH config (dry-run) | **16.5 ms** | 20.1, 16.5, 15.9 |
| List 50-file directory | **18.5 ms** | 17.5, 18.9, 18.5 |
| Import AWS/R2 config (dry-run) | **18.7 ms** | 18.7, 17.1, 20.1 |
| Import FileZilla XML (strip passwords) | **18.9 ms** | 18.2, 19.5, 18.9 |
| MCP `tools/list` (stateless `2026-07-28`) | **24.5 ms** | 22.6, 24.5, 24.7 |
| Sync diff 50 vs 10 `--exclude` globs | **46.6 ms** | 46.1, 51.6, 46.6 |
| Sync diff 50 vs 10 files (BLAKE3) | **53.1 ms** | 53.1, 53.8, 49.2 |
| Copy 50×64 KiB `parallel=8` (BLAKE3) | **132.2 ms** | 134.6, 129.4, 132.2 |
| Copy 50×64 KiB `--bandwidth 4M --checkpoint` | **583.6 ms** | 583.6, 579.5, 596.6 |
| Bench 200×64 KiB `parallel=1` (BLAKE3) | **3,197.8 ms** | 3459.8, 3197.8, 3088.7 |
| Bench 200×64 KiB `parallel=8` (BLAKE3) | **713.6 ms** | 710.5, 713.6, 728.3 |

On this local disk test, `parallel=8` cuts the 200×64 KiB BLAKE3-verified transfer time by **4.48×** compared to `parallel=1`. Remote SFTP/FTPS/S3 latency benefits even more from overlapping requests.

### UI framework spike (Phase 1 — 100,000 × 2 entries)

Recorded in [`docs/adr/002-ui-framework-choice.md`](docs/adr/002-ui-framework-choice.md):

| Metric | **GPUI `0.3.0` (D3D11)** | Iced `0.14.0` (`wgpu`) |
| :--- | :---: | :---: |
| Cold start (warm) | **204 ms** | 1,109 ms |
| Idle RAM (200k rows loaded) | **98.4 MB WS** | 244.5 MB WS |
| Max scroll frame time (144 Hz) | **7.94 ms** | 15.88 ms |

---

## Install

| Platform | Method | Status |
| :--- | :--- | :--- |
| **Windows (x64)** | [GitHub Release](https://github.com/TargetZero1/fery/releases/latest) (`Fery_0.8.0_x64-setup.exe`, `Fery-Portable.exe`, `fery-cli.exe`, `.zip`) | **Live** |
| **Windows Scoop** | `scoop bucket add fery https://github.com/TargetZero1/fery && scoop install fery/fery` | Manifest updated with live `v0.8.0` SHA256 |
| **Windows Winget / Chocolatey** | Manifests in `packaging/winget/` & `packaging/chocolatey/` | Ready (real `v0.8.0` SHA256) |
| **macOS (arm64 & x64)** | `scripts/build-macos.sh` · Homebrew Cask (`packaging/homebrew/fery.rb`) | Build script ready |
| **Linux (x64)** | `scripts/package-deb.sh` · `scripts/package-appimage.sh` · AUR & Flatpak manifests | Build scripts ready |

---

## CLI quick start

```bash
# Preview importing existing SSH, AWS/R2, or FileZilla configs (dry-run by default)
fery import --from all
fery import --from all --apply

# Manage saved profiles
fery profiles list

# List, copy, throttle/checkpoint, and delta-sync directories or saved profiles
fery ls ./dist
fery cp ./dist profile://r2-assets/releases --parallel 8 --verify
fery cp ./dist profile://r2-assets/releases --bandwidth 10M --checkpoint ./copy.ckpt.json --verify
fery sync ./dist profile://r2-assets/releases --verify
fery sync ./dist profile://r2-assets/releases --apply --delete --verify --bandwidth 10M --exclude "*.log" --exclude node_modules --max-delete 10 --max-delete-size 50M

# Self-contained BLAKE3-verified parallel transfer benchmark
fery bench --files 200 --size-kb 64 --parallel 8

# Opt-in hardened stdio MCP server (read-only by default; see docs/MCP.md)
fery mcp --profile r2-assets --prefix public

# Shell completions (bash, zsh, fish, powershell, elvish)
fery completions powershell > fery.ps1
```

---

## Security and trust

- **`unsafe_code = "forbid"`** across all 9 workspace crates.
- **No plaintext secrets saved to disk:** Profiles store only `AuthRef` handles; passwords live in the OS keychain (`windows-native`, `apple-native`, `linux-native-sync-persistent` + `crypto-rust`).
- **Atomic writes & traversal defense:** Local writes stage to a sibling temp file and rename atomically; relative paths are rejected on `..`, NUL bytes, or root escapes.
- **Supply chain:** Tracked `Cargo.lock`, `deny.toml`, and `SHA256SUMS.txt` on every release.

See [`SECURITY.md`](SECURITY.md) for disclosure instructions and [`CONTRIBUTING.md`](CONTRIBUTING.md) for engineering standards.

---

## Building from source

```bash
# Build both CLI and native GPUI desktop app
cargo build --locked --release -p fery-cli -p fery-desktop

# Verify formatting, lints, and tests
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

On Windows, run `scripts/build-windows.ps1 -OutDir release\v0.8.0` to build the portable binary, CLI zip, NSIS installer, and `SHA256SUMS.txt`. On macOS run `scripts/build-macos.sh`; on Linux run `scripts/package-deb.sh` and `scripts/package-appimage.sh`.

## License

MIT — see [`LICENSE`](LICENSE).
