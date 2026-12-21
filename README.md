<p align="center">
  <img src="site/img/logo.png" width="112" height="112" alt="Frostfall logo" />
</p>

<h1 align="center">Frostfall</h1>

<p align="center"><strong>Snow on every window. Magic on your desktop.</strong></p>

<p align="center">
  A free, open-source, ultra-lightweight seasonal desktop overlay for <strong>Windows 11</strong> and <strong>macOS</strong>.<br/>
  Pure Rust + GPU rendering &middot; Zero WebView &middot; Under 3 MB &middot; Private by design.
</p>

<p align="center">
  <a href="https://jojin1709.github.io/frostfall/"><img src="https://img.shields.io/badge/Website-Frostfall-b8202e?style=for-the-badge" alt="Website"></a>
  <a href="https://github.com/jojin1709/frostfall/releases/latest"><img src="https://img.shields.io/github/v/release/jojin1709/frostfall?style=for-the-badge&color=2273e0&label=Download" alt="Latest Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache--2.0-1d6b3a?style=for-the-badge" alt="License"></a>
  <a href="https://www.linkedin.com/in/jojin-john/"><img src="https://img.shields.io/badge/LinkedIn-Jojin%20John-0A66C2?style=for-the-badge&logo=linkedin&logoColor=white" alt="LinkedIn"></a>
</p>

<p align="center">
  <a href="https://jojin1709.github.io/frostfall/">Live Website</a> &middot;
  <a href="https://github.com/jojin1709/frostfall/releases/latest">Releases</a> &middot;
  <a href="https://github.com/jojin1709/frostfall/issues">Report a Bug</a> &middot;
  <a href="https://github.com/sponsors/jojin1709">Sponsor</a>
</p>

<p align="center">
  <img src="site/img/hero-night.png" width="880" alt="Frostfall winter night desktop preview" />
</p>

---

## Highlights

- **Real window-top physics** &mdash; snow piles up on the top edges of your open windows (and the macOS Dock), respects Z-order occlusion, and slides right off when you drag or close a window.
- **Truly click-through** &mdash; one borderless, transparent window per monitor. Every click passes straight through to the app underneath, never steals focus, and never appears in the taskbar or Alt-Tab.
- **Six cozy weather effects** &mdash; mix and match Snow, Sakura, Rain (with splashes &amp; optional subtle lightning), Autumn Leaves, Starfall (shooting stars bursting into sparks), and Fireflies that drift toward your resting cursor.
- **Interactive desktop toys** &mdash; spawn draggable **Snowmen**, growing **Christmas Trees** (up to 3, with ornaments, lights, and a golden star), and **Candy-Cane Slingshots**. Right-click any toy to remove it.
- **Tiny &amp; battery-friendly** &mdash; pure Rust + `wgpu` (DX12 on Windows, Metal on macOS). The release executable is **2.89 MB**, caps at 30/60 FPS, pauses automatically during fullscreen games/videos, and uses **0.000% CPU** when paused.
- **Private by design** &mdash; zero telemetry, zero ads, and never reads window titles, app names, or screen contents.

---

## Six Weather Effects

| Effect | Description |
| --- | --- |
| **Snow** | Soft drifting flakes that pile on visible window tops and slide off on move/close |
| **Sakura** | Gentle swaying cherry blossom petals across every monitor |
| **Rain** | Diagonal rain streaks with animated ground splashes and optional subtle lightning (off by default) |
| **Autumn Leaves** | Warm tumbling fall foliage for cozy autumn desktops |
| **Starfall** | Shooting stars streaking across the sky and bursting into sparks |
| **Fireflies** | Soft glowing lights that gently gather around your stationary cursor |

---

## Download &amp; Install

### Windows 11
1. Grab **`Frostfall-Setup-1.0.0.exe`** (or the `.msi` / portable `.zip`) from [**GitHub Releases**](https://github.com/jojin1709/frostfall/releases/latest).
2. Run it &mdash; Frostfall lives quietly in your **system tray** (snowman icon).
3. Right-click the tray icon anytime to switch effects, intensity (`Low` / `Medium` / `High`), frame rate (`30` / `60 FPS`), toys, `Pause 1 hour`, or `Quit`.

### macOS (Apple Silicon &amp; Intel)
1. Download the `.dmg` for your Mac (`arm64` or `x86_64`) from [**GitHub Releases**](https://github.com/jojin1709/frostfall/releases/latest).
2. Drag **`Frostfall.app`** into **Applications**.
3. Because builds are currently unsigned, right-click (or Control-click) `Frostfall.app` &rarr; **Open** &rarr; **Open** on first launch.

> Frostfall never asks for Screen Recording or Accessibility permissions.

---

## Quick Controls

- **Tray menu** is your primary control hub:
  - **Effects:** Snow, Sakura, Rain, Autumn Leaves, Starfall, Fireflies, Rain Lightning
  - **Intensity:** Low, Medium, High
  - **Toys:** Add Snowman, Add Christmas Tree (max 3), Add Slingshot
  - **Frame rate:** 30 FPS / 60 FPS
  - **Pause 1 hour** &middot; **Quit Frostfall**
- **Settings file:** stored locally in `%APPDATA%\Frostfall\settings.toml` (Windows) or `~/Library/Application Support/Frostfall/settings.toml` (macOS).
- **Custom packs:** drop a data-only TOML + PNG pack folder and set `pack_dir` in `settings.toml` ([Pack Authoring Guide](docs/PACK_AUTHORING.md)).

---

## Privacy &amp; Performance

| Metric | Value |
| --- | --- |
| Release binary size (`app.exe`) | **2.89 MB** |
| Idle CPU (paused) | **0.000%** |
| Rendering backend | `wgpu` DX12 (Windows) / Metal (macOS) |
| WebView / Electron overhead | **None (0 MB)** |
| Telemetry / window-title access | **Never** |

---

## Build From Source

```sh
git clone https://github.com/jojin1709/frostfall
cd frostfall
cargo run -p app --release          # launch Frostfall
cargo run -p app -- --debug         # FPS, particle count & window outlines
cargo run -p app -- --screenshot-test   # headless render check to screenshot.png
```

### Contributors &amp; Technical Docs
- [Contributing](CONTRIBUTING.md) &middot; [Security Policy](SECURITY.md) &middot; [Pack Authoring Guide](docs/PACK_AUTHORING.md) &middot; [Friends Relay Setup](relay/README.md) &middot; [Manual Test Checklist](docs/MANUAL_TEST.md)

---

<p align="center">
  Made with &#10084;&#65039; in India by <a href="https://www.linkedin.com/in/jojin-john/"><strong>Jojin John</strong></a> &middot;
  <a href="https://github.com/sponsors/jojin1709">Sponsor</a> &middot;
  <a href="mailto:jojinn1709@gmail.com">jojinn1709@gmail.com</a><br/>
  <sub>Licensed under <a href="LICENSE">Apache-2.0</a></sub>
</p>
