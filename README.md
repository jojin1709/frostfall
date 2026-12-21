 <p align="center">
  <img src="site/img/logo.png" width="112" height="112" alt="Frostfall logo" />
</p>

<h1 align="center">Frostfall</h1>

<p align="center">
  <strong>Bring a little winter magic to your desktop.</strong>
</p>

<p align="center">
  A lightweight, open-source seasonal desktop experience for Windows 11 and macOS.
  <br />
  Snow, falling leaves, shooting stars, and more — right on top of your windows.
</p>

<p align="center">
  <a href="https://github.com/jojin1709/frostfall/releases/latest">
    <img src="https://img.shields.io/github/v/release/jojin1709/frostfall?style=flat-square&color=b8202e&label=Latest%20Release" alt="Latest Release" />
  </a>
  <a href="https://github.com/jojin1709/frostfall/releases">
    <img src="https://img.shields.io/github/downloads/jojin1709/frostfall/total?style=flat-square&color=2273e0&label=Downloads" alt="Downloads" />
  </a>
  <a href="https://github.com/jojin1709/frostfall/stargazers">
    <img src="https://img.shields.io/github/stars/jojin1709/frostfall?style=flat-square&color=e3a52b" alt="Stars" />
  </a>
  <a href="https://github.com/jojin1709/frostfall/issues">
    <img src="https://img.shields.io/github/issues/jojin1709/frostfall?style=flat-square&color=8b5cf6" alt="Issues" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/jojin1709/frostfall?style=flat-square&color=1d6b3a" alt="License" />
  </a>
  <img src="https://img.shields.io/badge/Built%20with-Rust-orange?style=flat-square&logo=rust" alt="Built with Rust" />
</p>

<p align="center">
  <a href="https://jojin1709.github.io/frostfall/"><strong>Website</strong></a> ·
  <a href="https://github.com/jojin1709/frostfall/releases/latest"><strong>Download</strong></a> ·
  <a href="docs/PACK_AUTHORING.md">Documentation</a> ·
  <a href="https://github.com/jojin1709/frostfall/issues">Report an Issue</a>
</p>

<p align="center">
  <img src="site/img/hero-night.png" width="900" alt="Frostfall winter night desktop experience" />
</p>

---

## A desktop that feels alive.

Frostfall is a free, open-source desktop overlay that brings seasonal atmosphere and playful interactions to your everyday workspace.

Watch snow collect along your open windows, cherry blossoms drift across your screen, shooting stars cross the night sky, and tiny fireflies gather around your cursor.

Designed to stay out of your way while making your desktop feel a little more magical.

## Features

| Feature | Description |
|:--|:--|
| **Window-aware snow** | Snow accumulates along visible window edges and slides away when windows move or close. |
| **Click-through overlay** | Transparent, borderless overlays that never steal focus or interrupt your workflow. |
| **Six seasonal effects** | Snow, Sakura, Rain, Autumn Leaves, Starfall, and Fireflies. |
| **Interactive desktop toys** | Snowmen, growing Christmas trees, and candy-cane slingshots. |
| **Multi-monitor support** | Seasonal effects across your desktop displays. |
| **Performance controls** | Adjustable intensity and 30/60 FPS rendering. |
| **Custom effect packs** | Create and load your own data-only TOML and PNG packs. |
| **Privacy-first** | No telemetry, no advertisements, and no screen-content collection. |

## Seasonal Effects

<p align="center">
  <strong>Six ways to change the atmosphere of your desktop.</strong>
</p>

| Effect | Experience |
|:--|:--|
| ❄️ **Snow** | Drifting snowflakes with realistic window-top accumulation. |
| 🌸 **Sakura** | Delicate cherry blossom petals swaying across your displays. |
| 🌧️ **Rain** | Animated rain, ground splashes, and optional subtle lightning. |
| 🍂 **Autumn Leaves** | Warm autumn foliage tumbling through the air. |
| 🌠 **Starfall** | Shooting stars streaking across the sky and bursting into sparks. |
| ✨ **Fireflies** | Gentle lights that drift towards your resting cursor. |

## Interactive Desktop Toys

Frostfall is more than a collection of weather effects.

- **Snowmen** — bring little snowmen onto your desktop.
- **Christmas Trees** — grow up to three decorated trees with ornaments, lights, and golden stars.
- **Candy-Cane Slingshots** — add a playful interactive desktop toy.
- **Right-click to remove** — clear individual toys whenever you like.

## Lightweight by Design

Built in Rust with GPU-accelerated rendering through `wgpu`.

| Specification | Details |
|:--|:--|
| Rendering | `wgpu` |
| Windows backend | DirectX 12 |
| macOS backend | Metal |
| WebView / Electron | None |
| Release executable | 2.89 MB |
| Frame rate | 30 / 60 FPS |
| Paused CPU usage | 0.000% |
| Telemetry | None |

Frostfall automatically pauses during fullscreen games and videos to avoid unnecessary resource usage.

*Performance figures are based on the measured build and test environment; actual usage varies by hardware and system conditions.*

## Download & Installation

### Windows 11

1. Visit [GitHub Releases](https://github.com/jojin1709/frostfall/releases/latest).
2. Download the installer (`.exe`), MSI package, or portable ZIP.
3. Launch Frostfall.
4. Find the snowman icon in your system tray.
5. Right-click the icon to control your desktop experience.

### macOS

Supports both Apple Silicon (`arm64`) and Intel (`x86_64`).

1. Download the appropriate `.dmg` from [GitHub Releases](https://github.com/jojin1709/frostfall/releases/latest).
2. Drag `Frostfall.app` into Applications.
3. Since the current builds are unsigned, Control-click the app, select **Open**, and confirm on first launch.

> Frostfall does not request Screen Recording or Accessibility permissions.

<p align="center">
  <a href="https://github.com/jojin1709/frostfall/releases/latest">
    <img src="https://img.shields.io/badge/Download-Frostfall-b8202e?style=for-the-badge&logo=github&logoColor=white" alt="Download Frostfall" />
  </a>
</p>

## Controls & Customization

Manage Frostfall through its system tray menu.

| Control | Options |
|:--|:--|
| Weather | Snow, Sakura, Rain, Autumn Leaves, Starfall, Fireflies |
| Intensity | Low, Medium, High |
| Frame rate | 30 FPS, 60 FPS |
| Desktop toys | Snowman, Christmas Tree, Slingshot |
| Rain lighting | Optional lightning |
| Pause | Pause for 1 hour |
| Exit | Quit Frostfall |

### Configuration

Settings are stored locally.

**Windows**
```text
%APPDATA%\Frostfall\settings.toml
```

**macOS**
```text
~/Library/Application Support/Frostfall/settings.toml
```

### Custom Effect Packs

Frostfall supports custom data-only TOML and PNG packs.

To create your own, see the [Pack Authoring Guide](docs/PACK_AUTHORING.md).

## Privacy

Your desktop is yours.

Frostfall is designed with privacy in mind:

- No telemetry.
- No advertisements.
- No collection of window titles or application names.
- No reading or recording screen contents.
- No unnecessary permission requests.
- Local configuration storage.

## Build From Source

### Requirements

- Rust toolchain
- Cargo
- Git
- Platform-appropriate graphics dependencies

### Clone the repository

```bash
git clone https://github.com/jojin1709/frostfall.git
cd frostfall
```

### Run Frostfall

```bash
cargo run -p app --release
```

### Debug mode

```bash
cargo run -p app -- --debug
```

### Screenshot test

```bash
cargo run -p app -- --screenshot-test
```

## Documentation

| Resource | Description |
|:--|:--|
| [Contributing](CONTRIBUTING.md) | Contribute to Frostfall |
| [Security Policy](SECURITY.md) | Report security vulnerabilities |
| [Pack Authoring](docs/PACK_AUTHORING.md) | Create custom effect packs |
| [Friends Relay](relay/README.md) | Relay setup documentation |
| [Manual Testing](docs/MANUAL_TEST.md) | Manual testing checklist |
| [Releases](https://github.com/jojin1709/frostfall/releases) | Downloads and release notes |

## Contributing

Frostfall is open source, and contributions are welcome.

Whether you want to improve an existing effect, fix a bug, optimize performance, or introduce a new seasonal experience, your contributions can help make Frostfall better.

1. Fork the repository.
2. Create a feature branch.
3. Make your changes and test them.
4. Submit a pull request.

Please read [CONTRIBUTING.md](CONTRIBUTING.md) before submitting changes.

## Support the Project

If Frostfall brings a little joy to your desktop, consider:

- ⭐ Starring the repository.
- 🐛 Reporting bugs and suggesting improvements.
- 💻 Contributing code and documentation.
- ❤️ [Sponsoring the project](https://github.com/sponsors/jojin1709).

---

<p align="center">
  <strong>Make your desktop a little more magical.</strong>
  <br /><br />
  Made with ❤️ in India by <a href="https://www.linkedin.com/in/jojin-john/"><strong>Jojin John</strong></a>.
  <br />
  <a href="https://jojin1709.github.io/frostfall/">Website</a> ·
  <a href="https://github.com/jojin1709/frostfall">GitHub</a> ·
  <a href="https://github.com/sponsors/jojin1709">Sponsor</a>
  <br /><br />
  <sub>Licensed under <a href="LICENSE">Apache License 2.0</a>.</sub>
</p>
