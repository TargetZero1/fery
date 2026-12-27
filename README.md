# Fery

**Pure-Rust, zero-adware SFTP, S3, Cloudflare R2 & cloud file transfer engine and upcoming native desktop studio.**

*A fast, memory-safe, cross-platform alternative to FileZilla, Cyberduck, WinSCP, and macOS-only Transmit.*

> **Status: `v0.2.0` (Dual-Pane GPUI Desktop Studio, OS Keychain, CLI & Cross-OS Packaging)**
> Fery ships the modular pure-Rust core crates, native **GPUI `0.3.x`** dual-pane desktop app (204 ms warm start, ~98 MB idle RAM on 100k × 2 entries — see [`docs/adr/002-ui-framework-choice.md`](docs/adr/002-ui-framework-choice.md)), OS keychain integration (`keyring`), Quick Look preview, remote Edit-on-Save, 1-click importers, parallel BLAKE3-verified transfer engine, `fery` CLI, and cross-OS packaging scripts/manifests.

---

## Why Fery?

| Feature | **Fery** | FileZilla | Cyberduck | WinSCP | Transmit |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **License & Price** | **MIT · Free** | GPL (ad-bundled installer) / Pro $20–$40 | GPL (donation nags) | GPL (free) | $45 perpetual |
| **Platforms** | **Windows, macOS, Linux** | Windows, macOS, Linux | Windows, macOS | **Windows only** | **macOS only** |
| **Core Engine** | **Pure safe Rust (`unsafe_code = "forbid"`)** | C++ / wxWidgets | Java (JVM) | C++ / Delphi | Objective-C / Swift |
| **Protocols (Phase 0)** | **SFTP, S3, R2, B2, MinIO, WebDAV, Local** | FTP/SFTP (S3 paywalled) | Many | SFTP/FTP/S3/WebDAV | Many |
| **Plaintext Passwords on Disk** | **Never (`AuthRef` only)** | Yes (base64 XML) | Keychain | Optional | Keychain |
| **Parallel Transfers + BLAKE3 Verify** | **Built in** | Limited | Limited | Limited | Yes |

---

## Cross-OS Packaging & Build Scripts

| Platform | Formats / Manifests | Build Script |
| :--- | :--- | :--- |
| **Windows (x64)** | Portable `.exe`, NSIS installer, Scoop (`bucket/fery.json`), Winget, Chocolatey | `scripts/build-windows.ps1` |
| **macOS (arm64 & x64)** | `.app` + `.dmg`, Homebrew Cask (`packaging/homebrew/fery.rb`) | `scripts/build-macos.sh` |
| **Linux (x64)** | `.deb`, `.AppImage` + `.zsync`, AUR (`packaging/aur/`), Flatpak (`packaging/flatpak/`) | `scripts/package-deb.sh`, `scripts/package-appimage.sh` |

Release artifacts are produced via [`.github/workflows/release.yml`](.github/workflows/release.yml) with SHA-pinned Actions and `SHA256SUMS.txt`. Package manager manifests ship with `REPLACE_WITH_RELEASE_SHA256` placeholders until the first tagged release is published.

## Quick Start (Desktop & CLI)

```bash
# Run the native GPUI dual-pane desktop app
cargo run --release -p fery-desktop

# Inspect CLI version and available commands
fery --help

# Preview importing existing SSH, AWS/R2, or FileZilla configs (dry-run by default)
fery import --from ssh --path fixtures/importers/ssh_config
fery import --from aws --path fixtures/importers/aws_config
fery import --from filezilla --path fixtures/importers/filezilla_sitemanager.xml

# Add --apply to persist imported profiles (never stores raw passwords!)
fery import --from all --apply

# Manage saved profiles
fery profiles list
fery profiles show prod-web

# List, copy, and verify files across local paths and profiles
fery ls ./src
fery cp ./dist ./backup --parallel 8 --verify

# Run the built-in parallel transfer benchmark (temp dir, BLAKE3-verified, auto-cleaned)
fery bench --files 200 --size-kb 64 --parallel 8
```

---

## Workspace Architecture

Every crate enforces `unsafe_code = "forbid"` at the workspace level and follows a strict modular layout (<500 lines per file):

```text
fery/
├── crates/
│   ├── fery-core/      # Domain types, secret-free AuthRef, FeryUri parser, StorageBackend trait, atomic I/O, ProfileStore
│   ├── fery-import/    # Importers for ~/.ssh/config, AWS/R2 config, and FileZilla sitemanager.xml
│   ├── fery-cloud/     # Apache OpenDAL backend (fs, s3/R2/B2/MinIO, webdav) + moka TTL/LRU cache
│   ├── fery-sftp/      # Pure-Rust russh + russh-sftp client (TCP_NODELAY, strict host-key policy)
│   └── fery-transfer/  # Semaphore-bounded parallel transfer engine + BLAKE3 verification
├── apps/
│   └── cli/            # Thin `fery` CLI binary (`import`, `profiles`, `ls`, `stat`, `mkdir`, `rm`, `cp`, `bench`)
├── fixtures/
│   └── importers/      # Realistic dummy fixtures for automated importer regression tests
└── docs/
    ├── ROADMAP.md      # Incremental v0.1.0-alpha → v1.0.0 plan
    └── adr/            # Architecture Decision Records
```

---

## Security & Trust Model

- **Zero `unsafe` Rust** across every workspace crate.
- **No plaintext secrets saved to disk:** Profiles store only `AuthRef` references (SSH key paths, SSH agent, AWS profile names, env var names, or future OS keychain IDs). FileZilla `<Pass>` tags are stripped with an explicit warning.
- **Atomic writes & traversal defense:** Local writes stage to a sibling temp file and rename atomically; relative paths are validated against `..`, NUL bytes, and root escapes.
- **Reproducible supply chain:** `Cargo.lock` is tracked, `deny.toml` enforces RustSec & license checks, and CI pins every Action to a full commit SHA.

See [`SECURITY.md`](SECURITY.md) for disclosure instructions and [`CONTRIBUTING.md`](CONTRIBUTING.md) for engineering standards.

---

## Roadmap

See [`docs/ROADMAP.md`](docs/ROADMAP.md) for the full milestone breakdown from `v0.1.0-alpha` through the native dual-pane desktop studio (`v0.2.0`), Edit-on-Save (`v0.3.0`), visual folder/bucket sync (`v0.4.0`), optional hardened MCP server (`v0.5.0`), and `v1.0.0`.

## License

MIT — see [`LICENSE`](LICENSE).
