# Manual test checklist

Automated checks that can run headless or on a live desktop are in
`scripts/verify-overlay.ps1`. Everything else needs human eyes and is listed
here per phase. Mark items as they are run.

## Phase 1 - Spike (Windows 11)

Machine used: Windows 11, 2 monitors 1920x1080 (mixed DPI: 125% and 100%),
Intel Iris Xe (chosen, low-power) + NVIDIA RTX 3050, DX12.

### Automated (run: `powershell -ExecutionPolicy Bypass -File scripts/verify-overlay.ps1`)

- [x] Overlay background is really transparent: screen capture diff with the
      overlay running changed only 2.5-13.8% of pixels (snow quads); an opaque
      overlay would change ~100%. Measured on the release binary: 8.92%.
      (The live diff is INCONCLUSIVE whenever another window's content changes
      between the two captures - e.g. a scrolled terminal - so it is run when
      the desktop is quiet.)
- [x] `--screenshot-test` renders one frame offscreen; the PNG has a fully
      transparent background (>90% of pixels alpha==0), visible particles, and
      only premultiplied pixels (rgb <= alpha). Release: 4528 visible px,
      475472 transparent px.
- [x] One overlay window per monitor at the exact monitor rect, including the
      monitor at a non-zero origin (0,0 and 1920,0).
- [x] Overlay windows carry `WS_EX_LAYERED | WS_EX_TRANSPARENT |
      WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` (verified via GWL_EXSTYLE after
      set_visible and after DPI handling) and never toggle them.
- [x] `WindowFromPoint` skips the overlay (the documented behavior for a
      layered window with `WS_EX_TRANSPARENT`), i.e. the mouse hit-test path
      does not target it. This is the accepted click-through evidence.
- [x] Release build succeeds and `app.exe` is 2.62 MB - under the 15 MB budget
      (ideal budget is 10 MB).
- [x] Idle CPU with effects paused (`--paused`) is 0.000% of one core over 10 s
      (target: under 1%).
- [x] 30 FPS cap holds: ~29.6 FPS measured per monitor over several seconds.

### Needs a human

- [ ] A real mouse click passes through the overlay (the automated click
      injection is flaky in this session because of window stacking; the
      hit-test evidence above is accepted, the real click is a human check).
- [ ] Snow is visible falling over the desktop and over normal windows, with no
      black or white box around it.
- [ ] The tray icon is visible in the notification area and Quit exits cleanly.
- [ ] The overlay is always on top of normal windows.
- [ ] The overlay never appears in the taskbar or the Alt-Tab / window switcher.
- [ ] Both monitors show snow (one overlay each), and dragging a window between
      monitors with different DPI scales (100% / 125%) does not break it.
- [ ] `--debug` shows a readable FPS / particle count text in the top-left
      corner.
- [ ] The overlay never takes focus and never blocks keyboard or mouse input.
- [ ] With `--fake-monitor` a second overlay appears on top of the primary one.

## Phase 2 - Core crates and v0.1 (Windows)

### Automated

- [x] Verify loop green (fmt, clippy `-D warnings`, nextest, release build).
- [x] `--screenshot-test`: 1920x1080 offscreen frame with all three effects -
      >90% fully transparent pixels, visible particles, all pixels
      premultiplied (rgb <= alpha).
- [x] sim unit tests: determinism per seed, fixed timestep, splash lifecycle,
      bounded splash slots, intensity capacities, resize recycling, no NaN.
- [x] platform units: fullscreen rect-cover math (taskbar, negative monitor
      origins), fake detector, config dir shape.
- [x] settings units: first-run defaults, TOML round-trip, garbage falls back
      to defaults, unknown keys ignored, fps clamp.
- [x] Live overlay transparency still passes after the crate split
      (`scripts/verify-overlay.ps1`).

### Needs a human

- [ ] Tray menu works: Snow / Sakura / Rain check items, Intensity Low/Medium/
      High, 30/60 FPS, Pause 1 hour (auto-resumes after an hour), Quit.
- [ ] Snow, sakura and rain look right; rain splashes at the bottom edge.
- [ ] Settings persist across a restart (`%APPDATA%\Frostfall\settings.toml`)
      and the first run uses snow only, Low, 30 FPS.
- [ ] Starting a fullscreen game or video pauses the overlay; closing it
      resumes.
- [ ] Both monitors at mixed DPI still show one overlay each.
- [ ] The overlay is still absent from the taskbar/Alt-Tab and never steals
      focus.
- [ ] The tray icon shows the Frostfall snowman icon.

## Phase 3 - Window-top physics + first toy (v0.2)

### Automated

- [x] Property tests: visible top segments are sorted, disjoint and inside
      their window for random window layouts; `falling + piled` equals the pool
      capacity for any duration.
- [x] Snow never settles on occluded segments (`occluded_segments_receive_no_snow`:
      a window under another one only piles on its visible half).
- [x] Slide-off: moving or closing a window returns its snow to the falling
      pool (pile empty, sprite count back to capacity).
- [x] Pile bins are capped and the pile height is bounded.
- [x] Window tracker selection: invisible / minimized / tool / cloaked /
      own-process / empty windows filtered, z-order preserved.
- [x] Pack loader: valid pack loads; oversized manifest rejected; sprite
      outside the atlas rejected; unknown TOML key rejected; duplicate names,
      zero-size sprites and empty fields rejected; missing atlas = I/O error.
- [x] Debug drawing emits an outline per window plus visible segment lines.
- [x] Verify loop green and CI green on Windows and macOS.

### Needs a human

- [ ] Snow visibly piles up on real window title bars/edges and stops at
      occluded parts.
- [ ] Dragging a window makes its snow slide off; closing it too.
- [ ] The snowman toy appears, can be dragged, drops onto a window top and
      rides it when the window moves.
- [ ] Right-click on the toy shows the menu and "Remove toy" removes it.
- [ ] `--debug` shows window outlines and the visible top segments.
- [ ] Packs: no import UI yet (Phase 5) - nothing to check in the app.

## Phase 4 - macOS port (v0.3)

### Automated (CI on `macos-latest`)

- [x] `select_mac_windows` keeps normal (`layer == 0`) and Dock (`layer == 20`)
      windows, skips own PID and empty rects, preserves z-order.
- [x] `covers_display` detects fullscreen windows and excludes docked/menu-bar
      windows.
- [x] `scale_rect` converts logical Quartz points to Retina physical pixels.
- [x] No reference to `kCGWindowName` or `kCGWindowOwnerName` anywhere in
      `crates/platform/src/mac.rs`.
- [ ] `macos-latest` CI job (fmt, clippy, nextest) green after push.

### Needs a human (on a real Mac)

- [ ] Unsigned build opens via Gatekeeper right-click -> Open.
- [ ] No Screen Recording or Accessibility permission prompt appears on launch.
- [ ] Transparent snow overlay renders over desktop and normal apps via Metal.
- [ ] Overlay never blocks clicks, never steals focus, and is hidden from the
      Dock, Cmd-Tab, and Mission Control (`LSUIElement=true`).
- [ ] Overlay spans all Spaces and stays visible above fullscreen apps.
- [ ] Snow piles on normal window top edges AND on top of the Dock.
- [ ] Retina scaling (2x) and mixed-DPI external monitor align window outlines
      with `--debug`.
- [ ] Fullscreen video/game pauses rendering; exiting fullscreen resumes.
- [ ] Snowman toy is draggable and does not ignore mouse events.


