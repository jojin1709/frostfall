# Plan - Phase 1: Spike (gate: transparency works)

Goal: prove the riskiest tech on Windows 11 - a per-monitor, borderless, transparent,
always-on-top, click-through overlay rendering 2000 instanced snow quads with wgpu
(DX12 only), plus tray Quit, `--debug` overlay and `--screenshot-test`.

Out of scope (later phases): `sim`/`render`/`platform`/`assets`/`proto` crates, fullscreen
detector, settings persistence, CI workflow (Phase 2 adds it), macOS implementation
(Phase 4) - but Windows-only code stays behind `#[cfg(windows)]` so the crate compiles
on macOS.

## Files to create

- `Cargo.toml` - workspace root, release profile (`opt-level = "z"`, `lto = true`,
  `codegen-units = 1`, `strip = true`, `panic = "abort"`)
- `rust-toolchain.toml` - stable
- `.gitignore` - `/target`
- `crates/app/Cargo.toml`
- `crates/app/src/main.rs` - CLI flags (`--debug`, `--screenshot-test`, `--fake-monitor`),
  winit event loop, fixed 1/30 timestep, `ControlFlow::WaitUntil`, pause path
- `crates/app/src/overlay.rs` - one window per monitor (position/size in physical px,
  negative coords), no-activate / no taskbar / always-on-top
- `crates/app/src/win_style.rs` - `#[cfg(windows)]` Win32 ex-styles
  (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`) + DWM helpers;
  no-op stub elsewhere
- `crates/app/src/renderer.rs` - wgpu instance with `Backends::DX12` (Windows) only,
  `PowerPreference::LowPower`, one device, per-window surfaces, `PreMultiplied` alpha,
  instanced textured-quad pipeline (static unit quad, instance buffer)
- `crates/app/src/atlas.rs` - procedural snowflake sprites generated at startup (no PNG needed)
- `crates/app/src/particles.rs` - temporary minimal 2000-particle pool, seeded xorshift,
  fixed timestep (moves to `crates/sim` in Phase 2)
- `crates/app/src/tray.rs` - `tray-icon` + `muda` menu with Quit
- `crates/app/src/debug_text.rs` - tiny embedded 5x7 bitmap font drawn as quads
  (FPS, particle count) for `--debug`
- `crates/app/src/screenshot.rs` - offscreen render of one frame -> RGBA readback -> PNG
- `docs/deps.md` - one-line justification per dependency
- `docs/MANUAL_TEST.md` - Phase 1 checklist
- `docs/blockers.md` - only if the transparency gate fails

## Dependencies (each gets a line in docs/deps.md)

`winit` (windowing/monitors), `wgpu` (required renderer), `tray-icon` + `muda` (tray UI),
`windows` (Win32 styles/DWM), `tracing` + `tracing-subscriber` (logging standard),
`anyhow` (app errors), `bytemuck` (Pod casts), `pollster` (block on wgpu init),
`png` (screenshot encode; tiny, pure Rust). No `rand`: hand-rolled xorshift keeps
determinism and size down.

## Technical approach

1. Enumerate monitors with winit; create one window per monitor at
   `monitor.position()` with `monitor.size()` in physical pixels; borderless,
   transparent, always-on-top, no-activate, tool window, skip taskbar.
2. Click-through is permanent (`WS_EX_TRANSPARENT | WS_EX_LAYERED`), never toggled.
3. Transparency: configure surface alpha mode `PreMultiplied`. If the DX12
   flip-model swapchain (`CreateSwapChainForHwnd`) cannot present per-pixel alpha:
   try the DWM blur-behind route; if still failing, the gate fails ->
   `docs/blockers.md` with evidence + proposed fallback (DirectComposition
   composition swapchain, or softbuffer + tiny-skia as PHASES.md allows).
4. Single wgpu device shared by all windows; instanced quads from one atlas texture;
   instance buffer preallocated (no per-frame allocations).
5. Frame loop: fixed 1/30 step, `WaitUntil` pacing, rendering skipped entirely when
   paused / no active particles (idle CPU target <1%).
6. `--debug`: draw FPS + particle count via the 5x7 font on the primary overlay and
   log once per second.
7. `--screenshot-test`: render one frame offscreen (no window needed), read back,
   write `screenshot.png`, exit 0.
8. `--fake-monitor`: extra overlay at a synthetic rect to exercise the per-monitor
   path on single-monitor machines.

## Risks

1. **wgpu DX12 per-pixel transparency** (highest): flip-model swapchains may not
   support premultiplied alpha. Mitigation: spike a minimal transparent triangle
   first; document evidence; fallback proposal in `blockers.md` only.
2. **Mixed DPI**: use physical pixels end-to-end; risk of blurry/misplaced surfaces if
   logical sizes leak in. Mitigation: unit-test layout math, manual 100%/150% check.
3. **Negative monitor coordinates**: ensure no clamping when positioning windows.
4. **tray-icon + winit event-loop integration**: tray message pump quirks; poll
   `MenuEvent::receiver()` each tick.
5. **Idle CPU <1%**: vsync/present blocking can burn CPU even when paused; skip
   presents entirely while paused, measure with the documented PowerShell command.
6. **Release size**: wgpu + windows is heavy against the 15 MB target; LTO/strip are
   on from day one; measure with `cargo-bloat` if over.
7. **Windows-only code leaking**: keep all Win32 in `win_style.rs` behind `cfg`.

## Test plan

Automated:
- Unit tests: particle determinism (same seed -> same state), fixed-timestep
  accumulation, monitor-layout math (negative coords, mixed DPI scale factors),
  glyph quad generation.
- `--screenshot-test` as a smoke test: assert corner pixels are fully transparent
  (alpha == 0) and at least N pixels contain particle color with alpha > 0 (decode
  the PNG in a test).
- Full verify loop: fmt check, clippy `-D warnings`, `cargo test`, release build;
  record `app.exe` size.

Manual checklist (`docs/MANUAL_TEST.md`):
- transparent background really shows the desktop; clicks pass through
- always on top; not in taskbar/Alt-Tab
- 2 monitors: one overlay per monitor; mixed DPI; move a window between monitors
- tray icon visible, Quit works
- `--debug`: FPS reads ~30, particle count 2000
- idle CPU <1% when paused (measured numbers recorded)
