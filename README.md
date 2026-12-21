<p align="center">
  <img src="site/img/logo.png" width="120" height="120" alt="Frostfall logo" />
</p>

<h1 align="center">Frostfall</h1>

<p align="center"><em>Snow on every window.</em></p>

<p align="center"><em>A free, open-source, lightweight seasonal desktop overlay for Windows 11 and macOS - pure Rust, no WebView.</em></p>

<p align="center">
  <a href="https://jojin1709.github.io/frostfall/"><img src="https://img.shields.io/badge/Website-jojin1709.github.io%2Ffrostfall-b8202e?style=flat-square" alt="Website"></a>
  <a href="https://github.com/jojin1709/frostfall/releases/latest"><img src="https://img.shields.io/github/v/release/jojin1709/frostfall?style=flat-square&color=5aa2ff" alt="Latest Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache--2.0-30363d?style=flat-square" alt="License"></a>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Made%20with-Rust-000000?style=flat-square&logo=rust" alt="Made with Rust"></a>
  <br>
  <a href="https://github.com/jojin1709/frostfall"><img src="https://img.shields.io/github/stars/jojin1709/frostfall?style=social" alt="GitHub stars"></a>
  <a href="https://github.com/sponsors/jojin1709"><img src="https://img.shields.io/github/sponsors/jojin1709?style=social&label=Sponsor" alt="GitHub Sponsors"></a>
</p>

<p align="center">Pure Rust + wgpu · Zero WebView overhead · DX12 on Windows, Metal on macOS · Free and open source</p>

<p align="center">
  <a href="https://jojin1709.github.io/frostfall/">Website</a> ·
  <a href="https://github.com/jojin1709/frostfall/releases/latest">Download</a> ·
  <a href="https://github.com/jojin1709/frostfall/issues">Issues</a> ·
  <a href="https://github.com/sponsors/jojin1709">Sponsor</a>
</p>

<p align="center">Made in India 🇮🇳 by <a href="https://github.com/jojin1709">JOJIN JOHN</a> · <a href="https://github.com/sponsors/jojin1709">❤️ Sponsor me</a> · <a href="https://www.linkedin.com/in/jojin-john/">LinkedIn</a></p>

---

> **Status: Phases 1–7 implemented (v1.0 ready for release checks).** Transparent click-through per-monitor overlay for Windows 11 & macOS, all 6 weather effects (snow, sakura, rain + optional lightning, autumn leaves, starfall + sparks, fireflies), window-top snow physics with occlusion, draggable toys (snowman, Christmas tree, slingshot), strict data-only pack loader, versioned friend protocol + Cloudflare relay, and complete docs/packaging. See [docs/PHASES.md](docs/PHASES.md).

## Why Frostfall

- **Truly click-through overlay** - one borderless window per monitor that never blocks a click, never takes focus and never shows up in the taskbar or Alt-Tab.
- **Tiny and native** - pure Rust with `wgpu`, no Electron or WebView. The release binary (`app.exe`) is **2.89 MB** (budget: < 15 MB).
- **Low overhead** - 30 FPS cap (30/60 configurable), automatic render pause on fullscreen/toggle-off, **0.000%** measured idle CPU when paused (target: < 1%).
- **Private by design** - it never reads window titles or desktop content, and there is no telemetry.

## Roadmap

| Phase | What lands | Status |
| --- | --- | --- |
| 1 | Transparent click-through overlay spike, wgpu DX12, tray Quit | Done |
| 2 | Core crates (`sim`, `render`, `platform`), snow/sakura/rain, fullscreen pause, tray menu, settings | Done |
| 3 | Window-top snow physics, occlusion, first toy (snowman), pack loader | Done |
| 4 | macOS port (Metal, `objc2` NSWindow, `CGWindowListCopyWindowInfo`, `.dmg` workflow) | Done (real-Mac checklist in `docs/MANUAL_TEST.md`) |
| 5 | All 6 weather effects, lightning, cursor tracking, tree/slingshot toys, wallpaper setter, pack wiring | Done |
| 6 | `crates/proto`, Cloudflare Worker + Durable Object `relay/` (Hibernation API, vitest), AoC stub | Done |
| 7 | `CONTRIBUTING.md`, `SECURITY.md`, pack guide, `deny.toml`, WinGet & Homebrew manifests | Done |

Full details in [docs/PHASES.md](docs/PHASES.md).

## Build from source

```sh
git clone https://github.com/jojin1709/frostfall
cd frostfall
cargo run -p app --release          # run the overlay
cargo run -p app -- --debug         # with the FPS/particle debug overlay
cargo run -p app -- --screenshot-test   # render one frame to screenshot.png, headless
```

Requirements: stable Rust (see `rust-toolchain.toml`), Windows 11 with a DirectX 12 capable GPU or macOS with Metal.

### macOS (unsigned builds)

Release `.dmg` builds are unsigned until Apple Developer secrets are configured
in GitHub Actions. On first launch, macOS Gatekeeper may warn about an
unidentified developer:

1. Drag `Frostfall.app` into **Applications**.
2. Right-click (or Control-click) `Frostfall.app` -> **Open** -> **Open**.

Frostfall never requests Screen Recording or Accessibility permissions.

Verify loop (run before any change is considered done):

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace   # or cargo test --workspace
cargo build --release -p app
```

## Controls

Frostfall lives in the system tray. Right-click the tray icon for effects, intensity, FPS cap, pause and quit. Every overlay is click-through: use your desktop as usual while the snow falls.

## Architecture

```
crates/
  app        winit event loop, per-monitor overlays, tray menu, toy windows, settings
  sim        pure physics: 6 weather behaviors, height maps, occlusion (zero OS/GPU deps)
  render     wgpu instanced quads, procedural atlas (DX12 on Windows, Metal on macOS)
  platform   OverlayHost / WindowTracker / CursorProvider / WallpaperSetter / FullscreenDetector
  assets     data-only TOML + PNG community pack loader and validator
  proto      shared versioned JSON protocol for the optional friends relay
relay/       Cloudflare Worker + Durable Object WebSocket relay (TypeScript, Hibernation API)
packaging/   WinGet and Homebrew Cask manifests
site/        landing page, legal/help pages, and interactive demo (GitHub Pages)
docs/        phases, plans, deps justification, pack authoring, AoC design stub, manual tests
```

## Documentation
- [Contributing](CONTRIBUTING.md) · [Security Policy](SECURITY.md) · [Pack Authoring Guide](docs/PACK_AUTHORING.md) · [Relay Setup](relay/README.md) · [Manual Test Checklist](docs/MANUAL_TEST.md)

## Privacy

Frostfall never reads window titles or desktop content and never sends them anywhere. The only network traffic is the optional friends protocol.

## License

Apache-2.0 - see [LICENSE](LICENSE).

<p align="center">
  <sub>Developed by <strong>JOJIN JOHN</strong> · <a href="mailto:jojinn1709@gmail.com">jojinn1709@gmail.com</a></sub>
</p>
