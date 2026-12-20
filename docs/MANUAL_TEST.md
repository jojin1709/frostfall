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
