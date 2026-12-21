# Plan - Phase 3: Window-top physics + first toy (v0.2)

Source: docs/PHASES.md Phase 3. Goal: snow piles on real window tops (occlusion-aware),
the window tracker becomes real on Windows, debug visualizes it, the first toy (snowman)
exists as its own window, and a strict pack loader lands in `assets`.

## Scope

In: sim height-maps + occlusion clipping + accumulation + slide-off with conservation
tests; platform WindowTracker (win + fake + mac stub); debug drawing of window rects and
visible top segments; toy window manager + snowman toy; `assets` crate with strict
validation and example packs; procedural atlas remains the fallback.

Out (later phases): remaining toys/trees (5), macOS tracker (4), friends (6), egui UI (5).

## Files

- `crates/sim/src/geom.rs` - integer rects, interval subtraction, Z-order helpers.
- `crates/sim/src/heightmap.rs` - 1D snow height map per window top segment.
- `crates/sim/src/system.rs` - Scene gains window-aware snow: deposit on top edges,
  slide-off, conservation.
- `crates/platform/src/lib.rs` - `WindowTracker` trait, `TrackedWindow { id, rect, z }`.
- `crates/platform/src/win.rs` - real tracker (SetWinEventHook + DwmGetWindowAttribute).
- `crates/platform/src/fake.rs` - scriptable fake tracker.
- `crates/platform/src/mac.rs` - empty tracker until Phase 4.
- `crates/assets/` - manifest (TOML, deny_unknown_fields), loader (PNG limits), validation,
  3 example packs + tests.
- `crates/render/src/atlas.rs` - soft-circle cell (snowman body, debug dots).
- `crates/app/src/toy.rs` - toy window manager + snowman toy window.
- `crates/app/src/debug_draw.rs` - window rects + visible top segments as quads.
- `crates/app/src/{app.rs, overlay.rs}` - wiring, tracker polling, toy updates.
- `docs/deps.md`, `docs/MANUAL_TEST.md`.

## Design notes

### sim: occlusion + height maps
- Input per snapshot: windows sorted top-to-bottom (`TrackedWindow`), each with a rect.
- Visible top segments of window W: start with `[W.left, W.right)`, subtract the x-range
  of every window ABOVE W whose rect covers W's top edge line (`top <= W.top < bottom`).
  Pure interval math, tested with 3+ overlapping windows, touching edges, negative origins.
- Height map: fixed bins (4 px) over each visible segment, `f32` heights; capped.
- Snow particle reaching `W.top` inside a visible segment -> deposit into the bin and
  recycle the particle; the pile is drawn as extra sprites. Conservation invariant:
  `falling + deposited == capacity`.
- Slide-off: when W moves/closes, its pile is released back as falling particles
  (same bin x, y = top), keeping conservation.
- Height maps only exist for visible top segments; occluded parts never receive snow.

### platform: WindowTracker
- `snapshot() -> Vec<TrackedWindow>`; Windows impl uses `SetWinEventHook`
  (LOCATIONCHANGE, FOREGROUND, DESTROY, OUTOFCONTEXT) to set a dirty flag, debounced to
  <=10 Hz, then `EnumWindows` (z-order = enumeration order) + `DwmGetWindowAttribute`
  (EXTENDED_FRAME_BOUNDS, CLOAKED). Skips invisible, cloaked, minimized, tool windows and
  our own process. Reads ONLY rects/flags/pid - never titles (privacy rule).
- The filter + z-order selection is a pure function over raw candidates -> unit-testable.

### app: toys + debug
- Toy manager: each toy is its own small always-on-top transparent window,
  no-activate, NOT click-through. Snowman toy: ~72x96, draggable (`drag_window`),
  right-click context menu (muda) with "Remove".
- Riding: toy bottom center finds the nearest tracked window top below it and follows
  the window when it moves; otherwise rests at the screen bottom.
- Debug (`--debug`): 1 px outlines for every tracked window rect and 2 px lines for the
  visible top segments, in distinct colors, drawn through the same quad pipeline.

### assets: pack loader
- Manifest: `[pack] name/version/author`, `[[sprite]] name/x/y/w/h`; PNG atlas next to it.
- Limits: file <= 8 MB, atlas <= 4096x4096, <= 256 sprites, sprites inside the atlas,
  no duplicate names, unknown keys rejected (`deny_unknown_fields`).
- Three example packs in `crates/assets/packs/` (one valid, one oversized sprite,
  one unknown key) exercised by tests; render keeps the procedural atlas when a pack is
  missing or invalid.

## New dependencies (justified in docs/deps.md)

- `serde` + `toml` in assets - already workspace deps.
- `png` in assets - already used by app (same version).
- `proptest` (dev-only, sim) - shrinking property tests for occlusion/conservation;
  hand-rolled random tests would work but lose shrinking.
