# Contributing to Fery

Thank you for helping build **Fery**! We intentionally keep this repository small, modular, readable, and brutally honest about what works and what is still in progress.

## Engineering Standards

1. **Zero `unsafe` code:** Every crate inherits `[workspace.lints.rust] unsafe_code = "forbid"`.
2. **Domain crate boundaries:** Put logic in the right crate (`fery-core`, `fery-import`, `fery-cloud`, `fery-sftp`, `fery-transfer`). Frontends (`apps/cli` and future desktop UI) must stay thin adapters with zero duplicated business logic.
3. **Keep files readable (<500 lines):** If a `.rs` file approaches 450–500 lines, split it into cohesive submodules before adding more code.
4. **ADRs before major shifts:** Architecture changes (e.g., choosing a UI framework, changing caching semantics, adding a protocol crate) require a short ADR under `docs/adr/`.
5. **No silent secret storage:** Never serialize raw passwords, tokens, or secret keys into `profiles.toml`, fixtures, or logs. Use `AuthRef` and fake dummy values in tests/fixtures.
6. **Atomic I/O & bounded concurrency:** Local file writes use `fery_core::atomic::write_atomic`. Parallel transfers must be bounded by a semaphore to prevent OS file-descriptor exhaustion.

## Honest AI-Assisted Contributions

Using AI tools to accelerate coding, research, or tests is completely welcome — just be transparent about it in your PR description, **review every line you submit**, and attach real verification output (`cargo test`, benchmarks, or screenshots). Unverified giant code dumps will be asked to split into small, focused PRs.

## Local Development Setup

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Optional supply-chain check (if `cargo-deny` is installed):

```bash
cargo deny check
```

## Pull Request Checklist

- [ ] Change is scoped to a single feature, bug fix, or ADR.
- [ ] All touched `.rs` files remain concise and well-structured (<500 lines).
- [ ] Unit/integration tests cover the new behavior and edge cases.
- [ ] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` pass locally.
- [ ] No real credentials, IPs, or personal data appear in tests or fixtures.
