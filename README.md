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

> **Status: active development (Phases 1–4 implemented).** The transparent, click-through, per-monitor overlay runs on Windows 11 today with snow/sakura/rain, window-top snow physics, occlusion, a draggable snowman toy, and a strict pack loader. macOS support (`objc2` + Metal + `CGWindowListCopyWindowInfo`) is implemented and ready for real-Mac verification. See [docs/PHASES.md](docs/PHASES.md) for Phases 5–7.

## Why Frostfall

- **Truly click-through overlay** - one borderless window per monitor that never blocks a click, never takes focus and never shows up in the taskbar or Alt-Tab.
- **Tiny and native** - pure Rust with `wgpu`, no Electron or WebView. The release binary (`app.exe`) is **2.78 MB** (under the 15 MB budget).
- **Low overhead** - 30 FPS cap (30/60 configurable), render pause when nothing moves or a fullscreen app is detected, under 1% idle CPU.
- **Private by design** - it never reads window titles or desktop content, and there is no telemetry.

## Roadmap

| Phase | What lands | Status |
| --- | --- | --- |
| 1 | Transparent click-through overlay spike, wgpu DX12, tray Quit | Done |
| 2 | Core crates (`sim`, `render`, `platform`), snow/sakura/rain, fullscreen pause, tray menu, settings | Done |
| 3 | Window-top snow physics, occlusion, first toy (snowman), pack loader | Done |
| 4 | macOS port (Metal, `objc2` NSWindow, `CGWindowListCopyWindowInfo`, `.dmg` workflow) | In progress (CI pending real-Mac test) |
| 5 | Remaining weather, toys, packs, egui settings, wallpapers | Planned |
| 6 | Friends relay (Cloudflare Worker) and multiplayer gifts | Planned |
| 7 | Release polish | Planned |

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
  sim        pure physics: particles, weather behaviors, height maps, occlusion (zero OS/GPU deps)
  render     wgpu instanced quads, procedural atlas (DX12 on Windows, Metal on macOS)
  platform   OverlayHost / WindowTracker / FullscreenDetector (win.rs, mac.rs, fake.rs)
  assets     data-only TOML + PNG community pack loader and validator
site/        the landing page served by GitHub Pages
docs/        phases, per-phase plans, deps justification, manual test checklist
```

## Privacy

Frostfall never reads window titles or desktop content and never sends them anywhere. The only network traffic is the optional friends protocol.

## License

Apache-2.0 - see [LICENSE](LICENSE).

<p align="center">
  <sub>Developed by <strong>JOJIN JOHN</strong> · <a href="mailto:jojinn1709@gmail.com">jojinn1709@gmail.com</a></sub>
</p>
