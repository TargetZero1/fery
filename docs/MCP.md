# Fery MCP Server (`fery mcp`)

**Fery** ships an opt-in, hardened stdio Model Context Protocol (MCP) server so AI coding agents can inspect remote buckets, SFTP trees, or a jailed local folder without shell-scripting credentials or exposing your full disk.

Architecture and threat-model rationale live in [`docs/adr/004-mcp-server-security.md`](adr/004-mcp-server-security.md).

## Security defaults

- **Read-only by default:** Write tools (`fery_mkdir`, `fery_copy`, `fery_sync_apply`) are omitted and rejected unless you pass `--allow-write`. No delete tool is exposed over MCP.
- **Explicit jail required:** You must pass either `--root <dir>` or `--profile <name>`. There is no fallback to the current directory.
- **Segment-boundary & symlink jailing:** `PathJail` rejects `..`, `.`, control characters, backslashes, drive prefixes, colliding sibling prefixes (`/app` vs `/app_secrets`), escaping symlinks, and dangling symlinks.
- **Bounded I/O & pure `stdout`:** Incoming lines default to a `1 MiB` cap, `fery_read_text` defaults to `256 KiB` (hard ceiling `1 MiB`), `fery_list`/`fery_sync_diff` cap at `500` entries, `fery_copy` caps at `64 MiB`, and all `tracing` logs are routed strictly to `stderr`.
- **Secret redaction:** `fery_profiles` emits only non-secret metadata (`AuthRef` kind, never secrets). `fery_read_text` and all tool errors scrub PEM private keys, AWS/R2 `AKIA`/`ASIA` keys, JWTs, `Bearer` tokens, URL userinfo, and secret key/value pairs.

## CLI flags

```text
fery mcp (--root <DIR> | --profile <NAME>) [OPTIONS]

Options:
  --prefix <REL>          Restrict all operations to a relative subdirectory/prefix
  --profiles-path <PATH>  Override profiles.toml location
  --allow-write           Enable fery_mkdir, fery_copy, and fery_sync_apply (no deletes)
  --max-bytes <N>         Max bytes returned by fery_read_text (default 262144, cap 1048576)
  --max-entries <N>       Max entries returned by list/diff (default 500, range 1..=5000)
  --no-redact             Disable secret redaction on fery_read_text (errors stay redacted)
```

## Available tools

| Tool | Mode | Purpose |
| :--- | :--- | :--- |
| `fery_profiles` | Always | List saved profile metadata (secret-free) |
| `fery_list` | Always | List entries inside jailed root/prefix (capped) |
| `fery_stat` | Always | Inspect a single file or directory inside the jail |
| `fery_read_text` | Always | Bounded UTF-8 preview inside the jail (redacted by default) |
| `fery_sync_diff` | Always | Read-only dry-run sync diff between jailed paths (optional bounded `exclude` globs) |
| `fery_mkdir` | `--allow-write` | Create a directory inside the jail |
| `fery_copy` | `--allow-write` | Copy a regular file (up to 64 MiB) inside the jail |
| `fery_sync_apply` | `--allow-write` | Apply a delta sync inside the jail (optional bounded `exclude` globs; `delete_extra` always false) |

Both `fery_sync_diff` and `fery_sync_apply` accept an optional `exclude` array of glob patterns (`*`, `?`, `**`), capped at **32 patterns** and **128 characters** each. Backslashes, `..` segments, empty strings, and control characters are rejected, and matching uses `fery-transfer`'s linear-time DP matcher.

## Protocol support

- Legacy handshake (`2025-11-25`): `initialize` -> `notifications/initialized` -> `tools/list` / `tools/call`.
- Stateless requests (`2026-07-28`): direct `tools/list` / `tools/call` without a prior `initialize`.
- Unsupported requested versions return JSON-RPC error `-32022` with `"supported": ["2025-11-25", "2026-07-28"]`.

## Client configuration

### Claude Desktop

- Windows: `%APPDATA%\Claude\claude_desktop_config.json`
- macOS: `~/Library/Application Support/Claude/claude_desktop_config.json`

```json
{
  "mcpServers": {
    "fery": {
      "command": "fery",
      "args": ["mcp", "--profile", "r2-assets", "--prefix", "public"]
    }
  }
}
```

### Cursor / Windsurf / Claude Code (`.mcp.json`)

```json
{
  "mcpServers": {
    "fery": {
      "command": "fery",
      "args": ["mcp", "--root", "/path/to/workspace", "--prefix", "assets"]
    }
  }
}
```

### VS Code (`.vscode/mcp.json`)

```json
{
  "servers": {
    "fery": {
      "type": "stdio",
      "command": "fery",
      "args": ["mcp", "--profile", "r2-assets", "--prefix", "public"]
    }
  }
}
```

## Troubleshooting

- **`spawn fery ENOENT` on Windows:** Desktop GUI clients (Claude Desktop, Cursor) often do not inherit your shell `PATH`. Replace `"command": "fery"` with the absolute binary path, for example `"C:\\Users\\<you>\\AppData\\Local\\Programs\\Fery\\fery-cli.exe"` or `"C:\\Users\\<you>\\.cargo\\bin\\fery.exe"`.
- **Unexpanded variables in JSON config:** MCP JSON configs do not expand `%APPDATA%` or `${HOME}` automatically. Use full literal paths for `--root` and `--profiles-path`.
- **JSON parse errors / connection closed (`-32000`):** Stdio `stdout` must carry only JSON-RPC frames. **Fery** routes all `tracing` logs strictly to `stderr` even when `RUST_LOG=debug` is set. Check `%APPDATA%\Claude\logs\` on Windows (or your client's MCP Output pane) to read server logs.
- **Quick health probe:** Test the server directly in a shell before debugging client config:

  ```powershell
  '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"protocolVersion":"2026-07-28"}}}' |
    fery mcp --root .
  ```
