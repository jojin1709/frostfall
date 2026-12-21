# Contributing to Frostfall

Thanks for helping make Frostfall cozy, fast, and private!

## Setup
- Install stable Rust (see `rust-toolchain.toml`) with `rustfmt` and `clippy`.
- Optional: `cargo install cargo-nextest`.
- Relay development (optional): Node.js 20 LTS.

## Before Opening a PR
Run the verify loop:
```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace   # or: cargo test --workspace
cargo build --release -p app
```
When touching `relay/`:
```sh
cd relay && npm install && npm run typecheck && npm test
```

## Architecture Rules
- Pure Rust desktop app (no WebView, Electron, or Tauri).
- Keep `crates/sim`, `crates/assets`, and `crates/proto` free of `unsafe`.
- Never read or log window titles, app names, or desktop content.
- Justify any new dependency in `docs/deps.md` (name, why, size impact, license).
- Use small, conventional commits (`feat:`, `fix:`, `docs:`, `test:`, `ci:`).
