## Summary

- What changed and why:
- Related issue / ADR (if any):

## Architecture & Scope Check

- [ ] Change stays focused on a single feature, fix, or doc update.
- [ ] All modified `.rs` files remain concise (<500 lines) inside the right domain crate.
- [ ] Zero `unsafe` code added; zero plaintext secrets persisted or logged.

## Verification

Paste the actual commands run and key output (tests, clippy, benchmarks):

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## AI Assistance Disclosure (Optional but Appreciated)

- [ ] Written manually
- [ ] AI-assisted (reviewed every line and verified locally)
