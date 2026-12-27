# Security Policy

## Core Security Guarantees

- **100% pure safe Rust (`unsafe_code = "forbid"`):** Enforced at the workspace level across every Fery crate.
- **Zero telemetry & zero ads:** Fery never phones home, never bundles installers with third-party software, and works offline for local operations.
- **No plaintext secrets persisted to disk:** `RemoteProfile` stores only credential *references* (`AuthRef`: SSH key file path, SSH agent, AWS profile name, environment variable name, or OS keychain handle). Importers such as FileZilla XML explicitly strip embedded plaintext/base64 passwords and emit a warning instead.
- **Path-traversal protection:** `fery_core::atomic::sanitize_rel_path` rejects `..`, NUL bytes, and unexpected root prefixes before touching local destinations.
- **Atomic local writes:** Local writes land in a temporary sibling file and rename atomically, preventing truncated destination files on crashes or interrupted transfers.
- **Tracked `Cargo.lock` & supply-chain hygiene:** All builds use a committed `Cargo.lock` and CI workflows pin every GitHub Action to a full commit SHA.

## Supported Versions

| Version | Supported |
| :--- | :---: |
| `0.1.0-alpha.x` | Yes (active development) |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities (especially path traversal, credential exposure, SSH host-key verification bypass, or remote code execution).

Instead, report vulnerabilities privately via **GitHub Security Advisories** (`https://github.com/TargetZero1/fery/security/advisories/new`).

Please include:
1. Affected version, OS, and protocol backend (`local`, `s3`/`r2`, `sftp`, `webdav`, or importer).
2. Minimal reproduction steps or test fixture (with dummy credentials only).
3. Impact assessment and suggested fix if you have one.

We aim to acknowledge reports within 72 hours and ship a verified regression test alongside every security fix.
