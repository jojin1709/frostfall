# Plan - Phase 4: macOS port (v0.3)

Source: docs/PHASES.md Phase 4. Goal: real macOS overlay host, privacy-safe
window tracker (bounds/layer/owner PID only — never titles), Dock edge support,
macOS fullscreen detector, Retina scale handling, notarization-ready `.dmg`
workflow, and macOS manual test checklist.

## Scope

In:
- `crates/platform/src/mac.rs`:
  - `MacOverlayHost` using `objc2` + `objc2-app-kit`: per-screen `NSWindow`
    level above normal windows (screen-saver/status level), `canJoinAllSpaces` +
    `fullScreenAuxiliary`, `ignoresMouseEvents = true`, transparent background,
    no shadow, excluded from window cycling/Mission Control.
  - `MacToyWindow`: clickable no-activate toy window (`ignoresMouseEvents = false`,
    `canJoinAllSpaces`, hidden from Mission Control).
  - `MacWindowTracker`: `CGWindowListCopyWindowInfo` (`kCGWindowListOptionOnScreenOnly |
    kCGWindowListExcludeDesktopElements`), debounced at 20 Hz (50 ms). Reads ONLY
    `kCGWindowNumber`, `kCGWindowBounds`, `kCGWindowLayer`, `kCGWindowOwnerPID`.
    NEVER reads `kCGWindowName` (avoids the Screen Recording permission prompt).
    Includes the Dock (`layer == 20`) as a tracked top edge.
  - `MacFullscreenDetector`: checks if any front/on-screen normal window from
    another PID covers a display bounds.
  - Pure, cross-platform testable selection/fullscreen helpers (no OS FFI in tests).
- `crates/platform/Cargo.toml`: add macOS-only dependencies already in `Cargo.lock`
  (`objc2 = "0.5"`, `objc2-app-kit = "0.2"`, `core-foundation = "0.9"`,
  `core-graphics = "0.23"`).
- `crates/platform/src/lib.rs`: expose macOS context menu stub note / `mac` module.
- `dist-workspace.toml` / `.github/workflows/macos-dmg.yml`: notarization-ready
  `.dmg` workflow for `aarch64-apple-darwin` and `x86_64-apple-darwin` with
  optional signing/notarization secrets (unsigned build still succeeds).
- `docs/deps.md`: justify new macOS-only dependencies.
- `docs/MANUAL_TEST.md`: add macOS checklist for human verification.
- `README.md`: document Gatekeeper right-click-open for unsigned macOS builds.

Out (later phases):
- Remaining weather/toys/egui/wallpaper (Phase 5).
- Relay/friends (Phase 6).
- Release polish (Phase 7).

## Risks & mitigations

- **No local Mac on this Windows dev machine:** keep all filtering, Dock-edge,
  and fullscreen-cover math in pure Rust functions tested on Windows too, and
  rely on GitHub Actions `macos-latest` CI for real Objective-C/CoreGraphics
  compilation and tests.
- **Screen Recording prompt:** strictly never reference `kCGWindowName` or
  `kCGWindowOwnerName` anywhere in `mac.rs`.
- **Retina mixed-DPI scaling:** winit provides physical pixel `OverlayRect`s;
  CGWindow bounds are in logical points, so multiply by the display's backing
  scale factor when converting to physical pixels.

## Test plan

- Pure unit tests for `select_mac_windows` (filters own PID, empty rects,
  negative layers, keeps normal layer `0` and Dock layer `20`, preserves z-order)
  and `covers_display` (fullscreen cover vs normal/menu-bar window).
- Run local verify loop (`fmt`, `clippy`, `test`, `build --release -p app`).
- Push to GitHub and verify `macos-latest` CI job is green.
