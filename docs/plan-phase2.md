# Plan - Phase 2: Core crates and v0.1 (Windows)

Source: docs/PHASES.md Phase 2. Goal: refactor the Phase 1 spike into the real
workspace (sim, render, platform, app), add the v0.1 runtime features, CI and a
draft v0.1.0 release. Windows is the supported OS this phase; macOS must at
least compile and pass tests in CI.

## Scope

In: crate split, deterministic sim (snow, sakura, rain + splashes), render crate
with the procedural atlas, FullscreenDetector pause, tray menu (effects,
intensity, FPS 30/60, pause 1 hour, quit), TOML settings in the OS config dir,
first-run defaults, ci.yml (windows + macos), cargo-dist for a Windows
.msi/.exe draft release.

Out (later phases): window tracking / window-top physics (3), macOS overlay
implementation (4), packs / toys / egui / wallpaper (5), friends relay (6).
WindowTracker and WallpaperSetter are NOT stubbed now - they arrive with the
phases that use them (no empty scaffolding).

## Workspace after Phase 2

```
app -> {render, platform, sim}
render -> sim types only
platform -> (winit, windows) ; never leaks cfg into other crates
sim -> nothing
```

## Files

- `Cargo.toml` - add sim/render/platform members + workspace deps.
- `crates/sim/` - `src/lib.rs`, `rng.rs`, `timestep.rs`, `particle.rs`,
  `behaviors.rs`, `sprite.rs`, `pool.rs`.
- `crates/render/` - `src/lib.rs`, `gpu.rs`, `pipeline.rs`, `atlas.rs`,
  `offscreen.rs` (screenshot readback helper moved from app).
- `crates/platform/` - `src/lib.rs` (traits), `win.rs`, `mac.rs`, `fake.rs`,
  `config.rs` (config dir path).
- `crates/app/` - slim `main.rs`, `app.rs`, `overlay.rs`, `tray.rs`,
  `settings.rs`, `debug_text.rs` (stays in app).
- `.github/workflows/ci.yml`, cargo-dist config, release workflow.
- `docs/deps.md` (new deps), `docs/MANUAL_TEST.md` (Phase 2 checklist).

## Crate design

### sim (pure, `#![forbid(unsafe_code)]`)
- `Rng` (xorshift32), `FixedTimestep` - moved from the spike.
- `Weather` = Snow | Sakura | Rain; per-effect pools with fixed capacity
  (intensity scales capacity: Low/Medium/High).
- Behaviors: snow (fall + sway), sakura (slow fall, stronger sway, petal
  sprite), rain (fast fall, thin streak) with a splash burst (short-lived
  upward particles) when a drop reaches the bottom.
- Fixed-capacity pool with slot recycling (splashes reuse slots) so the
  instance buffer never grows and particle count is conserved.
- Output `Sprite { pos, size, alpha, variant }` - render maps it to its GPU
  instance; sim knows nothing about wgpu.

### render (`#![forbid(unsafe_code)]` where possible)
- `Gpu` (instance/adapter/device/queue), `QuadPipeline` (instanced textured
  quads, premultiplied blend), procedural atlas (snow, petal, rain streak,
  splash + solid white cell for text).
- Backend per target: dx12 on Windows, metal on macOS (target-specific wgpu
  features in Cargo.toml).
- `offscreen::render_sprite_frame(...) -> Vec<u8>` used by `--screenshot-test`.

### platform
- `OverlayHost`: apply click-through/no-activate/tool-window styles once after
  winit's last style write and on DPI change (win), no-op (mac).
- `FullscreenDetector`: foreground window covers an entire monitor and is not
  our own window / the desktop / the taskbar (win); always `false` with a
  one-time warn (mac, until Phase 4); settable fake for tests.
- `config_dir()`: `%APPDATA%\Frostfall` (win), `~/Library/Application Support/
  Frostfall` (mac), temp dir (fake).
- Fakes for every trait (used by app logic tests).

### app
- Tray (tray-icon + muda): Effects submenu (Snow/Sakura/Rain check items),
  Intensity (Low/Medium/High), FPS (30/60), Pause 1 hour (check item, auto
  resume), Quit. Toys/Friends/Wallpaper/Settings arrive in later phases.
- `settings.rs`: TOML load/save at `config_dir()/settings.toml`, atomic write
  (temp file + rename), defaults on first run or parse error (warn).
  First-run defaults: snow only, Low, 30 FPS (AGENTS.md).
- Single `PauseState` enum (EffectsOff / Fullscreen / Timed) to avoid pause
  sources fighting each other; rendering stops when any is active.
- Fullscreen polled at 1 Hz, not per frame.
- First run: tray tooltip + info log. A balloon notification is not exposed by
  tray-icon; noted as an accepted gap unless a cheap Shell_NotifyIcon path
  appears during implementation.
- `--debug` and `--screenshot-test` keep working, reusing render/sim.

## New dependencies (each gets a line in docs/deps.md)

- `serde` + `toml` - settings file (TOML mandated by PHASES.md). Both are
  already in the dependency graph transitively, so marginal size is small.
- `winit` / `wgpu` / `tray-icon` / `muda` / `windows` - existing, restructured
  per crate (target-specific wgpu features).

## CI and release

- `.github/workflows/ci.yml`: push/PR on windows-latest and macos-latest -
  fmt, clippy `-D warnings`, nextest (installed via taiki-e/install-action).
- cargo-dist: `cargo dist init` (if unavailable locally, hand-write
  `dist-workspace.toml` + the generated `release.yml` for the CI action
  version), target `x86_64-pc-windows-msvc`, installers `msi` + `nsis`,
  tag `v0.1.0` -> draft release.

## Risks

1. macOS CI compile: cfg leakage, wgpu metal feature wiring, tray-icon/winit
   build differences. Mitigation: platform is the only crate with cfg;
   mac.rs is explicit about being Phase 4.
2. Local toolchain is windows-gnu while CI/cargo-dist use windows-msvc - a
   link-only difference could first appear in CI. Mitigation: keep deps pure
   Rust; CI is the gate.
3. cargo-dist may not be installed locally; config/action version drift.
4. Fullscreen detection false positives (desktop, taskbar) / negatives
   (borderless games). Mitigation: monitor-cover heuristic + exclusions +
   manual checklist.
5. Tray check-item state drifting from settings. Mitigation: settings is the
   single source of truth; menu rebuilt from it; pure mapping functions tested.
6. Settings file corruption on crash. Mitigation: atomic write, defaults on
   parse error.
7. Instance budget with 3 effects x High intensity x 2 monitors. Mitigation:
   preallocated pools, cap per overlay, measure CPU.
8. Pause-state interactions (effects off + fullscreen + timed pause).
   Mitigation: single enum, unit tests.

## Test plan

Automated (cargo nextest):
- sim: determinism per seed, fixed timestep, splash lifecycle, slot
  conservation, bounds/no-NaN after long runs, intensity scaling.
- platform: fake detector, config path shape per target.
- app: settings TOML round-trip + defaults on garbage, tray action -> settings
  mapping, pause-state combination logic.
- render: atlas invariants, sprite -> instance conversion.
- `--screenshot-test` PNG alpha assertion (Windows; runs on the dev machine).
- Full verify loop: fmt, clippy, nextest, release build; report size.

Manual (`docs/MANUAL_TEST.md` Phase 2): tray menu items actually work, effects
visually correct, intensity changes, FPS 30/60, pause 1 hour countdown, fullscreen
game/video pauses the overlay, settings persist across restart, first-run
defaults, both monitors at mixed DPI.

## Definition of Done

Verify loop green, CI green on both OSes, docs updated (deps, manual test),
size reported, v0.1.0 draft release produced by CI, no new TODOs without an
issue note.
