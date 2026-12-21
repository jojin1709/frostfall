# Plan - Phase 5: Remaining weather, toys, packs & wallpaper (v0.4)

Source: docs/PHASES.md Phase 5. Goal: deliver all 6 weather effects (adding
autumn leaves, starfall with sparks, fireflies attracted to a stationary cursor,
and subtle reduced-motion-aware rain lightning), platform `CursorProvider` +
`WallpaperSetter` traits (Windows + macOS + fake), Christmas tree (max 3,
growth stages) and slingshot toys, runtime pack validation wiring (`assets`),
and expanded tray menu.

## Scope

In:
- `crates/sim/src/weather.rs` & `crates/sim/src/system.rs`:
  - Expand `Weather` from 3 to 6 variants: `Snow`, `Sakura`, `Rain`, `Leaves`,
    `Starfall`, `Fireflies`.
  - Add bounded sparks ring for `Starfall` meteors hitting the lower half.
  - Add `set_cursor(Option<[f32; 2]>)` + stationary-cursor attraction for
    `Fireflies`.
  - Add optional subtle `lightning` state (off by default, max 2 flashes/min,
    disabled under `reduce_motion`).
- `crates/render/src/atlas.rs`:
  - Add procedural cells for autumn leaf, star streak, firefly glow, and
    soft tree/ornament accents. Keep `Atlas::new()` zero-external-PNG.
- `crates/platform/src/lib.rs`, `win.rs`, `mac.rs`, `fake.rs`:
  - `CursorProvider` trait (read cursor position without global hooks).
  - `WallpaperSetter` trait (Windows `SystemParametersInfoW`, macOS
    `osascript` / NSWorkspace helper, fake for tests).
  - `reduce_motion() -> bool` helper (OS accessibility preference).
- `crates/app/src/settings.rs`:
  - Persist all 6 weather toggles, `lightning` (default `false`), and
    `pack_dir: Option<PathBuf>`.
- `crates/app/src/tray.rs`:
  - All 6 effects + Lightning toggle, Intensity, Frame rate, Toys submenu
    (Snowman, Christmas tree, Slingshot), Wallpaper submenu (Clear/Reset or
    import info), Pause 1 hour, Quit.
- `crates/app/src/toy.rs`:
  - Support `ToyKind::{Snowman, Tree, Slingshot}` with max 3 Christmas trees,
    visible growth stages over time, ornaments/lights/star, and candy-cane
    slingshot visual.
- `crates/app/src/app.rs` & `overlay.rs`:
  - Wire `CursorProvider` polling into `Scene::set_cursor` (only when
    `Fireflies` is enabled).
  - Respect `reduce_motion` on first run (Low intensity, lightning off).
  - Validate optional `pack_dir` via `assets::load_pack` on startup, falling
    back cleanly to the procedural atlas on error.

Out (follow-up commit):
- On-demand `egui` Settings / Toy Picker / Packs import window (kept separate
  so core Phase 5 stays small, fast to verify, and under the 15 MB binary
  budget).

## Risks & mitigations

- **Lightning harshness:** capped at max 2 subtle flashes per minute, low alpha
  (`<= 0.12`), off by default, and forced off when `reduce_motion` is true.
- **No global cursor hooks:** `CursorProvider::cursor_pos()` is polled only
  while `Fireflies` is active using OS query APIs (`GetCursorPos` on Windows).
- **Cross-platform CI:** all new macOS paths are guarded cleanly behind
  `cfg(target_os = "macos")` with unit tests covering pure logic on both OSes.

## Test plan

- `sim`: unit tests for `Leaves`, `Starfall` + sparks, `Fireflies` stationary
  cursor attraction, lightning rate cap + default off + reduced-motion disable.
- `platform`: fake `CursorProvider` and `WallpaperSetter` tests.
- `app`: settings round-trip for all 6 effects + lightning, toy kind limits
  (max 3 trees), tree growth stage progression.
- Full verify loop (`fmt`, `clippy`, `test`, `build --release -p app`) + report
  release binary size.
