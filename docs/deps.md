# Dependencies - justification log

One line per dependency: name, why, size impact, license. Size impact is qualitative
until measured in the release binary; final binary size is reported per phase.

## Phase 1 (app crate)

- winit - windowing, monitor enumeration, event loop (per-monitor overlay windows). Large-ish (windowing core), MIT/Apache-2.0.
- wgpu - required GPU renderer (dx12 only on Windows, PreMultiplied alpha, instanced quads). Largest single dependency; MIT/Apache-2.0. Necessary per AGENTS.md hard rule 5.
- tray-icon - system tray icon (AGENTS.md UI: tray is the primary UI). Small, MIT/Apache-2.0.
- muda - native tray menu (Quit item now, full menu in Phase 2). Small, MIT/Apache-2.0.
- windows - Win32 extended window styles (click-through, no-activate, tool window) and DWM transparency helpers (AGENTS.md hard rule 6). Bindings only, small code size, MIT/Apache-2.0.
- tracing - structured logging per coding standards. Tiny, MIT.
- tracing-subscriber - log output for `tracing`, default level warn. Small, MIT.
- anyhow - error handling in the app crate per coding standards. Tiny, MIT/Apache-2.0.
- bytemuck - safe Pod casts for vertex/instance/uniform buffers. Tiny, MIT/Apache-2.0/Zlib.
- pollster - block on wgpu async init calls. Tiny, MIT/Apache-2.0.
- png - encode `--screenshot-test` frame to PNG (pure Rust). Small, MIT/Apache-2.0.

No `rand`: a 32-bit xorshift gives deterministic seeding with zero dependency weight.

## Phase 2 (crate split)

- serde - derive (de)serialization for the settings file; already in the graph transitively via winit/muda, so marginal size is small. MIT/Apache-2.0.
- toml - settings format mandated by PHASES.md ("TOML settings in the OS config dir"); already in the graph transitively, small. MIT/Apache-2.0.
- No new runtime crates otherwise: sim/render/platform were split from code that already existed in app.

## Phase 3 (window-top physics, toys, packs)

- proptest (dev-only, sim) - shrinking property tests for occlusion segments and particle conservation. Dev dependency: zero release size. MIT/Apache-2.0.
- thiserror (assets) - typed library errors per coding standards; already in the graph via wgpu. MIT/Apache-2.0.
- muda (platform) - native context menu for toy windows; same version already used by app. MIT/Apache-2.0.

## Phase 4 (macOS port, `cfg(target_os = "macos")` only)

- objc2 0.5 (platform, macOS only) - configure NSWindow click-through, window level, and Space/Mission Control collection behavior; already in `Cargo.lock` via winit. MIT.
- core-foundation 0.9 (platform, macOS only) - read `CGWindowListCopyWindowInfo` dictionaries (bounds, layer, owner PID only); already in `Cargo.lock` via winit. MIT/Apache-2.0.
- core-graphics 0.23 (platform, macOS only) - `CGWindowListCopyWindowInfo` and display bounds/scale for Retina & fullscreen detection; already in `Cargo.lock` via winit. MIT/Apache-2.0.

## Phase 6 (protocol & relay)

- serde_json 1 (proto) - versioned JSON wire format shared with the Cloudflare relay (AGENTS.md workspace layout). Small, MIT/Apache-2.0.
- thiserror 2 (proto) - typed protocol validation errors; already in workspace via `assets`. MIT/Apache-2.0.
