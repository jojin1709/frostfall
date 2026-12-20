# docs/PHASES.md - copy each phase prompt into OpenCode one at a time

## 0. One-time setup (you, not the agent)

### Install (Windows 11 dev machine)
1. Git for Windows
2. Rust via rustup (stable, `x86_64-pc-windows-msvc`), then: `rustup component add clippy rustfmt`
3. Visual Studio Build Tools 2022 -> workload "Desktop development with C++" + Windows 11 SDK
4. Cargo tools: `cargo install cargo-nextest cargo-dist cargo-deny cargo-bloat`
5. Node.js 20 LTS, then `npm i -g wrangler`
6. GitHub CLI (`gh auth login`) and OpenCode (+ your model provider key)
7. Free accounts: GitHub, Cloudflare (run `wrangler login`)
8. Optional: RenderDoc (GPU debugging), Aseprite or LibreSprite or Krita (sprites), ScreenToGif (demo GIFs)

### macOS
You can't test the overlay on Windows. Use GitHub Actions `macos-latest` for build and tests, and get a real Mac (friend/borrowed) for the manual checklist before v0.3. Locally on a Mac: `xcode-select --install`.

### Repo bootstrap
```
mkdir frostfall && cd frostfall && git init
# put AGENTS.md at the repo root, this file at docs/PHASES.md
mkdir docs && git add . && git commit -m "docs: agent rules and phases"
gh repo create frostfall --public --source=. --push
opencode        # run in repo root, then /init is NOT needed because AGENTS.md exists
```
Tip: in OpenCode use Plan mode (Tab) first for each phase prompt, review the plan, then switch to Build mode.

---

## Phase 1 - Spike (gate: transparency works)
```
Read AGENTS.md fully. Execute PHASE 1 ONLY.
Goal: prove the riskiest tech on Windows 11. Create the Cargo workspace root with the release profile, and a minimal `app` crate (add other crates only when used).
Build: one winit window per monitor, borderless, transparent, always-on-top, click-through, hidden from taskbar/Alt-Tab, wgpu (dx12 only, PreMultiplied alpha, low-power adapter) drawing 2000 instanced snow quads falling at 30 FPS, tray icon with Quit.
Verify: transparent background really shows the desktop, clicks pass through, works with 2 monitors and mixed DPI (if only one monitor, add a fake second-overlay test path), idle CPU under 1% with effects paused.
Add `--debug` overlay (FPS, particle count) and `--screenshot-test` (render one frame to PNG).
Write docs/plan-phase1.md first. If wgpu DX12 transparency does not work, document it in docs/blockers.md with evidence and propose the fallback (DirectComposition or softbuffer+tiny-skia) instead of silently switching.
Finish with: verify loop output, release binary size, and manual test results.
```

## Phase 2 - Core crates and v0.1 (Windows)
```
Execute PHASE 2 ONLY. Phase 1 is done.
Refactor the spike into crates: sim, render, platform (windows impl + fake), app.
Implement in sim: deterministic particle pools and behaviors for snow, sakura, rain (splashes), with seeded RNG and fixed timestep. In render: instanced renderer + procedural fallback atlas (no external PNGs needed).
Add: FullscreenDetector (pause rendering for fullscreen apps), tray menu per AGENTS.md UI rules (effects toggle, intensity, FPS 30/60, pause 1 hour, quit), settings persisted to a TOML file in the OS config dir, first-run defaults.
Add GitHub Actions ci.yml (windows-latest + macos-latest: fmt, clippy, test) and cargo-dist config for a Windows .msi/.exe release.
Definition of Done: everything in AGENTS.md DoD, plus docs/MANUAL_TEST.md with a Windows checklist, and a tagged v0.1.0 draft release produced by CI.
```

## Phase 3 - Window-top physics + first toy (v0.2)
```
Execute PHASE 3 ONLY.
sim: 1D height-map per visible window top, occlusion clipping with Z-order intervals, accumulation, slide-off on window move/close, particle conservation. Property tests required.
platform/win.rs: WindowTracker using SetWinEventHook + DwmGetWindowAttribute (EXTENDED_FRAME_BOUNDS, CLOAKED), skip minimized/tool/own windows, snapshot-based and debounced.
Debug overlay must draw window rects and visible top segments.
Toys: toy window manager in app; implement ONE toy, the snowman: small transparent no-activate draggable window, drops onto a window top and rides it, right-click menu to remove.
assets crate: TOML + PNG pack loader with strict validation + 3 example packs tests. Wire the procedural atlas as fallback.
DoD as usual plus tests proving snow never renders on occluded segments.
```

## Phase 4 - macOS port (v0.3)
```
Execute PHASE 4 ONLY.
Implement platform/mac.rs via objc2: per-screen NSWindow, high level, canJoinAllSpaces + fullScreenAuxiliary, ignoresMouseEvents=true, hidden from Dock/Mission Control. WindowTracker via CGWindowListCopyWindowInfo at 20 Hz reading ONLY bounds/layer/owner PID (never titles). Include the Dock as a top edge. FullscreenDetector for macOS. Retina scale handling.
Metal backend only. CI must build and test on macos-latest. Produce a notarization-ready .dmg workflow in cargo-dist, with signing steps behind secrets that are optional (unsigned build still works and README documents the Gatekeeper right-click-open step).
Update docs/MANUAL_TEST.md with a macOS checklist for a human to run.
```

## Phase 5 - Remaining weather, toys, packs (v0.4)
```
Execute PHASE 5 ONLY.
Add autumn leaves, starfall (shooting stars -> sparks), fireflies (attracted to a stationary cursor; read cursor via platform trait only, no hooks), rain lightning (subtle, off by default, reduced-motion aware).
Toys: Christmas tree (max 3, growth stages, ornaments/lights/candy canes/star), slingshot window. Yeti (steals snowmen) last and only if frame budget allows.
Egui on demand: Settings, Toy Picker, Packs import with plain-language validation errors.
Wallpaper: WallpaperSetter trait + Windows impl + macOS impl; one-click seasonal presets.
```

## Phase 6 - Relay and friends (v0.5)
```
Execute PHASE 6 ONLY.
proto: versioned serde JSON messages (pair request/accept, note, gift train, snowball, block).
relay (TypeScript): Cloudflare Worker + Durable Object with WebSocket Hibernation API. 6-char short-lived invite codes, mutual acceptance, block, rate limits, size caps. vitest + miniflare tests for all of it. Include wrangler.toml and deploy instructions; check current free-tier limits in the docs and note them in relay/README.md.
app: tokio-tungstenite client with reconnect/backoff, Friends egui window, incoming note UI, gift elf train animation, snowball throw. Everything off by default until the user opts in. Never send desktop content.
Age of Christmas mini-game is OUT OF SCOPE for this phase; write a design stub in docs/ only.
```

## Phase 7 - Release polish
```
Execute PHASE 7 ONLY.
README with GIFs and install steps, LICENSE (MIT or Apache-2.0), CONTRIBUTING, pack-authoring guide with a sample pack, SECURITY.md, WinGet manifest and Homebrew cask tap, cargo-deny in CI, size and idle-CPU numbers in README. Run the full verify loop and manual checklists, then tag v1.0.0.
```

---

## Optional OpenCode extras
- `.opencode/agent/reviewer.md` (read-only subagent). Use it after each phase:
```
---
description: Strict reviewer for Frostfall phases
mode: subagent
tools:
  write: false
  edit: false
  bash: false
---
Review the diff against AGENTS.md hard rules, the phase Definition of Done, and the verify loop.
List violations, risky unsafe code, perf risks (per-frame allocations, wasted wakeups), and missing tests.
Be blunt, no praise, no rewrites.
```
- Run it with: `@reviewer review phase N against AGENTS.md`.

## Rules of thumb when the agent drifts
- Agent starts coding the next phase: say "Stop. Re-read AGENTS.md rule 1 and finish the current phase DoD."
- Agent switches stack: say "That violates AGENTS.md hard rule N. Write it to docs/blockers.md with evidence instead."
- Agent says done without output: say "Paste the verify loop results and the binary size."
