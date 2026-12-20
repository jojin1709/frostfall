# AGENTS.md - Seasonal Overlay (working name: Frostfall)

Free, open-source, lightweight, pure-Rust seasonal desktop overlay for Windows 11 and macOS.
Weather effects, window-top snow physics, clickable desktop toys, friend multiplayer via a free Cloudflare relay.

## How you must work (read first)
1. Work in PHASES (see docs/PHASES.md). Do ONE phase at a time. Never start the next phase until the current phase's Definition of Done passes.
2. Before coding a phase: write a short plan in docs/plan-<phase>.md (files to touch, risks, test plan). Then implement.
3. After every meaningful change run the verify loop below. Never claim "done" without pasting the real command output summary.
4. If a requirement is impossible or risky, STOP and write the problem in docs/blockers.md instead of silently changing the design.
5. Small commits, one concern each. Conventional commit messages (feat:, fix:, refactor:, test:, docs:, ci:).
6. Do not add dependencies without a one-line justification in docs/deps.md (name, why, size impact, license).

## Verify loop (run in this order, all must pass)
```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace      # fallback: cargo test --workspace
cargo build --release -p app
```
Relay (when touched): `cd relay && npm ci && npm run typecheck && npm test`.
Report release binary size after every phase that changes dependencies (target: app.exe under 15 MB, ideally under 10 MB).

## Hard architecture rules (do not violate)
1. Pure Rust app. NO WebView, NO Electron, NO Tauri. Relay is the only TypeScript.
2. Release profile: `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.
3. One borderless, transparent, always-on-top, fully click-through overlay window PER MONITOR. Never one window spanning monitors. Handle mixed DPI and negative monitor coordinates.
4. The weather overlay window is PERMANENTLY click-through. Never toggle its hit-testing. Every clickable toy (snowman, tree, slingshot) is its own small transparent draggable native window.
5. Rendering: `wgpu` with ONLY `dx12` (Windows) and `metal` (macOS) backends, `PreMultiplied` alpha, low-power adapter, instanced textured quads + one texture atlas, default 30 FPS cap (30/60 configurable), automatic render pause when: effects toggled off, a fullscreen game/video is detected, or the overlay has no active particles. Idle CPU target: under 1%.
6. Window tracking:
   - Windows: `windows` crate, `SetWinEventHook` (EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_DESTROY) + `DwmGetWindowAttribute` with DWMWA_EXTENDED_FRAME_BOUNDS and DWMWA_CLOAKED. Skip cloaked, minimized, tool windows, and our own windows.
   - macOS: `CGWindowListCopyWindowInfo` (OnScreenOnly) at about 20 Hz. Read ONLY bounds, layer, owner PID. NEVER read window titles (this avoids the Screen Recording permission prompt). Never request that permission.
   - Compute Z-order occlusion so snow piles only on VISIBLE, uncovered top segments.
7. `egui` is NOT in the main render loop. Spawn it on demand for Settings / Friends / Toy Picker and fully destroy it on close.
8. Community packs are data-only: PNG atlas + TOML manifest. NO scripting. Enforce max file size, max dimensions, max sprite count, reject unknown keys.
9. Privacy: never log or transmit window titles, app names, or any desktop content. Network sends only friend-code protocol messages.
10. Relay safety: mutual friend-code acceptance, short-lived invite codes, block button, per-connection rate limit, message size cap, text length cap, WebSocket Hibernation API on the Durable Object.

## Workspace layout
```
Cargo.toml            workspace root + release profile
crates/sim            pure physics (particles, 6 weather behaviors, window-top height-maps, occlusion clipping, slide-off). ZERO OS/GPU deps. Heavily unit-tested, deterministic (seeded RNG, fixed timestep).
crates/render         wgpu instanced quad renderer, procedural fallback atlas (app works with zero external PNGs)
crates/platform       traits OverlayHost, WindowTracker, WallpaperSetter, FullscreenDetector; win.rs and mac.rs behind cfg
crates/assets         TOML + PNG pack loader and validator
crates/proto          serde JSON protocol shared by app and relay (versioned)
crates/app            binary: winit loop, tray-icon + muda, per-monitor overlays, toy window manager, egui on demand, tokio WS client
relay/                Cloudflare Worker + Durable Object (TypeScript, Hibernation API), vitest tests
docs/                 PHASES.md, plan-*.md, blockers.md, deps.md, DESIGN.md
.github/workflows/    ci.yml (fmt, clippy, test on windows-latest + macos-latest), release.yml (cargo-dist)
```
Dependency direction: app -> {render, platform, assets, proto, sim}; render -> sim types only; sim -> nothing. Platform code never leaks `cfg` into other crates.

## Coding standards
- Stable Rust only. `#![forbid(unsafe_code)]` in sim, assets, proto. Unsafe allowed only in platform/ with a `// SAFETY:` comment.
- No `unwrap()`/`expect()` outside tests and startup invariants. Use `thiserror` for libs, `anyhow` in app.
- No allocations in the per-frame hot path in sim/render (preallocate particle pools).
- Every platform trait has a fake implementation for tests.
- Log with `tracing`; default level warn; `--debug` flag enables a debug overlay (FPS, particle count, window rects, occlusion segments).

## Testing rules
- sim: unit + property tests (snow never falls below a visible window top, slide-off conserves particles, occlusion intervals correct with 3+ overlapping windows).
- platform: trait fakes for logic; real-OS behavior verified by manual checklist in docs/MANUAL_TEST.md (you cannot see the screen, so add `--debug` overlay and a `--screenshot-test` mode that renders one frame to PNG headlessly).
- relay: vitest with miniflare for pairing, mutual accept, block, rate limit.
- CI must pass on windows-latest and macos-latest before any phase is "done".

## UI / UX rules
- Tray menu is the primary UI. Order: Effects (toggle + submenu per effect) / Intensity (Low, Medium, High) / Toys / Friends... / Wallpaper / Settings... / Pause 1 hour / Quit.
- First run: tray notification "Frostfall is running in your system tray", default = snow only, Low intensity, 30 FPS, so a new user is never overwhelmed.
- Settings window (egui, on demand): Effects, Performance (FPS cap, pause on fullscreen, battery saver), Packs (import folder, validation errors shown plainly), Friends, About. Dark and light follow OS.
- Respect OS "Reduce motion": if set, start with Low intensity and no lightning.
- Toys: drag to move, right-click menu (remove, size), double-click snowman to roll, tree grows over time with a visible stage. Never steal keyboard focus (no-activate windows).
- Overlay must never block input, never show in taskbar/Alt-Tab/Mission Control, never take focus.
- Visual style: soft, cozy, low-contrast particles with slight alpha variation; no harsh flashes (lightning is a subtle brief brighten, max 2 per minute, off by default).
- Accessibility: all settings reachable from tray without a mouse-only gesture; clear "Quit" always present.

## Definition of Done (every phase)
Verify loop green, CI green on both OSes, docs updated, size reported, manual checklist items for that phase ticked in docs/MANUAL_TEST.md, no new TODOs without an issue note.

## Things you must NOT do
- Do not scaffold all crates with empty stubs and call it progress.
- Do not add Tauri, WebView, Bevy, SDL, or any game engine.
- Do not request macOS Screen Recording or Accessibility permission.
- Do not add telemetry or analytics.
- Do not hard-code secrets; relay URL comes from config/env with a sensible default.

## Lessons learned

- Click-through on Windows requires BOTH `WS_EX_LAYERED` and `WS_EX_TRANSPARENT`.
  `WS_EX_TRANSPARENT` alone is not enough: layered-window hit testing only skips
  the window when both are set.
- Apply extended window styles AFTER winit's last style write (`set_visible`),
  and re-apply them on DPI change: winit rewrites `GWL_EXSTYLE` from its own
  flags on every style update.
- wgpu DX12 needs the DirectComposition presentation path
  (`Dx12SwapchainKind::DxgiFromVisual`) for per-pixel alpha; the default
  HWND flip-model swapchain is always opaque. The window also needs
  `with_no_redirection_bitmap(true)`.
- Pinned versions as resolved in Phase 1: winit 0.30.13, wgpu 31.0.1,
  tray-icon 0.28.0, muda 0.22.3.
- The test machine has 2 monitors at mixed DPI (125% + 100%); test both and
  never assume a single monitor or a single scale factor.
