# ADR 002: Desktop UI Framework Selection (`GPUI`)

- **Status:** Accepted (`gpui 0.3.x` + `gpui_platform 0.3.x`)
- **Date:** 2026-12-27

## Context

In earlier projects (e.g., Paperbat), rewriting the desktop UI framework mid-flight caused churn, CSP/DPI bugs, and oversized single-file components. For Fery, we shipped the pure-Rust engines and CLI *first* (`v0.1.0-alpha.1`), then ran a focused dual-pane UI spike rendering **100,000 synthetic entries side-by-side** (200,000 total rows) before starting the desktop app.

## Candidates

1. **GPUI (`gpui 0.3.0` + `gpui_platform 0.3.0`, D3D11 backend on Windows)** — Apache-2.0
   - GPU-native rendering with built-in `uniform_list` virtualization and zero WebView overhead.
   - Fast-moving pre-1.0 API surface (e.g., `gpui_platform` split, `cx.open_window` returning a `Task`).
2. **Iced (`iced 0.14.0`, default `wgpu` + `tiny-skia` features)** — MIT
   - Clean Elm architecture and smaller dependency graph.
   - No built-in 100k-row virtual table; requires manual `Space` spacer + `on_scroll` viewport windowing (`2,400,000 px` virtual height at `24 px` row height).
3. **Tauri v2** (Fallback only if pure-native hit a blocker — **not needed**)

## Phase 1 Spike Results (Windows 11)

**Test Environment & Harness:**
- **OS:** Microsoft Windows 11 Home Single Language (Build 26300)
- **CPU / GPU:** 13th Gen Intel Core i7-13650HX · Intel UHD Graphics / NVIDIA GeForce RTX 4050 Laptop GPU
- **Toolchain:** `rustc 1.101.0` (`stable-x86_64-pc-windows-msvc`), `CARGO_BUILD_JOBS=4`
- **Build profile:** `edition = "2024"`, `#![forbid(unsafe_code)]`, `opt-level = 3`, `lto = "thin"`, `strip = true` (thin LTO used for fast spike builds; production uses fat LTO)
- **Workload:** `1280 × 760` dual-pane window, **100,000 entries per pane (200,000 total)**, `24 px` fixed row height, column headers, click-to-select, keyboard navigation (`Up`/`Down`/`Tab`). After first frame (`IDLE_READY`), hold idle for `2 s` for RAM sampling, then run a 121-frame programmatic scroll sweep across smooth scrolls and large random jumps on both panes.

| Metric | **GPUI `0.3.0` (D3D11)** | **Iced `0.14.0` (`wgpu`)** |
| :--- | :---: | :---: |
| **Cold start (1st run)** | **217.25 ms** | 3,155.15 ms |
| **Cold start (warm runs)** | **204.02 – 224.28 ms** | 1,108.61 – 1,195.13 ms |
| **Idle RAM (post-`IDLE_READY`, warm)** | **98.36 MB WS / 94.38 MB Priv** | 244.52 MB WS / 286.50 MB Priv |
| **Post-scroll / Peak RAM (warm)** | **101.96 MB WS / 98.08 MB Priv** | 201.84–247.68 MB WS / 222.89–289.70 MB Priv |
| **Peak RAM (1st run)** | **151.38 MB WS / 129.00 MB Priv** | 301.19 MB WS / 310.94 MB Priv |
| **Scroll mean frame time / FPS** | **6.902 – 6.930 ms (144.3 – 144.9 FPS)** | 6.934 – 7.543 ms (132.6 – 144.2 FPS) |
| **Scroll p50 / p95 frame time** | **6.936–6.957 ms / 7.651–7.745 ms** | 6.864–6.949 ms / 8.112–14.498 ms |
| **Scroll p99 / max frame time** | **7.838–8.402 ms / 7.942–8.499 ms** | 13.973–15.310 ms / 15.705–15.880 ms |
| **Release binary size (`thin` LTO, stripped)** | 12.49 MB (`13,098,496` B) | **10.18 MB** (`10,677,760` B) |
| **Cold compile (`CARGO_BUILD_JOBS=4`)** | 178 s (131 s + 47 s link) · 583 crates | **124 s** (84 s + 40 s link) · 383 crates |
| **100k-row virtualization** | **Built-in `uniform_list`** | Manual `Space` + `on_scroll` windowing |
| **License (`deny.toml` compatible)** | Apache-2.0 (allowed) | MIT (allowed) |
| **Windows MSVC build** | Clean (native D3D11, no `fxc.exe` needed) | Clean (`wgpu` + `tiny-skia`) |

## Ergonomics & Build Notes

- **Windows build path length:** Both crates have deep MSVC proc-macro build outputs (`windows-implement`, etc.); developers building on Windows under deeply nested directories should keep `CARGO_TARGET_DIR` short to stay under `MAX_PATH` (260 chars).
- **GPUI `0.3.0` specifics verified:** `gpui_platform = "0.3.0"` provides `application()`, `uniform_list` requires an explicit `std::ops::Range<usize>` annotation in `cx.processor`, and `cx.open_window(...)` returns a `Task<Result<...>>` handled with `.detach_and_log_err(cx)`.
- **Iced `0.14.0` specifics verified:** Programmatic scrolling moved to `iced::widget::operation::scroll_to`, and `iced::time::every` requires the `tokio` or `smol` feature flag. Note that manual `Space` spacer virtualization did not hit `f32` clamping failures at `2.4M px`, but `wgpu` startup + shader initialization cost 1.1–3.2 s and consumed ~2.5× more memory than GPUI's native D3D11 renderer.
- **Cross-platform verification pending:** Linux (`wayland`/`x11`) and macOS (`Metal`) runtime checks will run during Phase 2. (GitHub Actions billing lock currently prevents automated CI runners from starting on `TargetZero1/fery` until resolved on the GitHub account.)

## Decision

Adopt **GPUI (`gpui 0.3.x` + `gpui_platform 0.3.x`)** for Fery's Phase 2 dual-pane desktop studio.

**Rationale:** GPUI wins decisively on every runtime dimension that differentiates Fery from FileZilla, Cyberduck, and WebView wrappers:
- **~5.5× faster warm cold start** (204 ms vs. 1,109 ms; **14.5× faster** on cold launch: 217 ms vs. 3,155 ms).
- **~2.5× lower idle and peak RAM** (~98–102 MB vs. ~245–248 MB working set warm; ~151 MB vs. ~301 MB first-run peak).
- **2× lower worst-case frame time** at 144 Hz (max **7.94–8.50 ms** vs. **15.71–15.88 ms**), with zero dropped frames across 100k-row jumps.
- **First-class `uniform_list` virtualization** eliminates custom spacer math and keeps dual-pane file list code concise.
- **Clean `#![forbid(unsafe_code)]` Windows D3D11 build** with no external C/OpenSSL/WebView2 runtime dependencies.

The trade-offs (+2.31 MB release binary, +54 s cold compile, pre-1.0 API churn) are well contained by isolating all UI code in `apps/desktop` behind `fery-core::StorageBackend` and pinning versions in `Cargo.lock`.
