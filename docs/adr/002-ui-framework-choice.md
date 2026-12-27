# ADR 002: Desktop UI Framework Evaluation (Phase 1 Spike)

- **Status:** Proposed (Spike Scheduled for Phase 1)
- **Date:** 2026-12-27

## Context

In earlier projects (e.g., Paperbat), rewriting the desktop UI framework mid-flight caused churn, CSP/DPI bugs, and oversized single-file components. For Fery, we deliberately ship the pure-Rust engines and CLI *first* (`v0.1.0-alpha`), then run a focused 1-screen dual-pane UI spike before writing any full desktop app.

## Candidates

1. **GPUI** (with `gpui-component` / `gpui-kit`):
   - *Pros:* 120 FPS GPU-native rendering, zero WebView RAM overhead, proven viral desktop reception (`Zed`, `Argus`, `RustyFiles`).
   - *Cons:* Fast-moving API surface, Windows DX11/DX12 edge cases must be tested early, smaller drag-and-drop/accessibility ecosystem.
2. **Iced** (`wgpu` + `tiny-skia`):
   - *Pros:* Battle-tested pure-Rust architecture (`COSMIC`, `Sniffnet`), clean Elm message model, predictable cross-platform packaging.
   - *Cons:* Can become verbose for complex multi-pane state; table virtualization needs careful design.
3. **Tauri v2** (Fallback only if pure-native hits a blocker):
   - *Pros:* Fastest UI iteration, rich OS drag-and-drop and accessibility.
   - *Cons:* Relies on system WebView2/WebKitGTK, weaker "zero WebView" differentiation.

## Phase 1 Spike Exit Criteria

Build a minimal dual-pane prototype rendering **100,000 synthetic entries** side-by-side and record:
- Cold-start time (ms) and idle RAM (MB)
- Scroll frame time (p95 ms) while resizing panes
- Native drag-and-drop, keyboard focus, and clipboard behavior on Windows + Linux + macOS
- Release binary size impact

Record final selection and measurements in a follow-up update to this ADR before starting Phase 2.
