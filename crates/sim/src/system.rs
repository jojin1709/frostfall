//! Scene: fixed-capacity particle pools per enabled weather effect, plus
//! window-top snow piles.
//!
//! Every pool has a fixed size and recycles slots (falling particles respawn at
//! the top, rain splashes live in a bounded ring, settled snow occupies its
//! slot until the pile slides off). Nothing allocates per frame once the pools
//! exist, and the whole scene is deterministic for a given seed.

use crate::geom::{self, RectI};
use crate::heightmap::{HeightMap, BIN_WIDTH, PARTICLE_HEIGHT};
use crate::rng::Rng;
use crate::sprite::Sprite;
use crate::weather::{self, Particle, StepResult, Weather};

/// A window top the snow can settle on. The slice order is z-order,
/// topmost first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowInfo {
    pub id: u64,
    pub rect: RectI,
}

/// Effect density. Capacities are per effect per overlay window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intensity {
    Low,
    Medium,
    High,
}

impl Intensity {
    pub const ALL: [Intensity; 3] = [Intensity::Low, Intensity::Medium, Intensity::High];

    pub fn capacity(self) -> usize {
        match self {
            Intensity::Low => 500,
            Intensity::Medium => 1200,
            Intensity::High => 2500,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Intensity::Low => "Low",
            Intensity::Medium => "Medium",
            Intensity::High => "High",
        }
    }
}

/// Bounded number of live splashes per rain pool.
const SPLASH_CAPACITY: usize = 192;
/// Bounded number of live sparks per starfall pool.
const SPARK_CAPACITY: usize = 192;
/// Minimum seconds between lightning flashes (max 2 per minute).
const LIGHTNING_COOLDOWN_SECS: f32 = 30.0;
/// Maximum alpha for a subtle lightning brighten.
const LIGHTNING_MAX_ALPHA: f32 = 0.12;

struct Pool {
    particles: Vec<Particle>,
    splashes: Vec<Particle>,
    splash_cursor: usize,
}

impl Pool {
    fn new(weather: Weather, capacity: usize, rng: &mut Rng, width: f32, height: f32) -> Self {
        let particles = (0..capacity)
            .map(|_| weather::spawn(weather, rng, width, height, true))
            .collect();
        Self {
            particles,
            splashes: Vec::with_capacity(SPLASH_CAPACITY),
            splash_cursor: 0,
        }
    }
}

/// Snow settled on one window top.
struct Pile {
    id: u64,
    rect: RectI,
    map: HeightMap,
    /// (particle slot in the snow pool, bin) for every settled particle.
    slots: Vec<(usize, u32)>,
}

/// All particle pools and window piles of one overlay window.
pub struct Scene {
    width: f32,
    height: f32,
    intensity: Intensity,
    rng: Rng,
    pools: [Option<Pool>; Weather::COUNT],
    windows: Vec<WindowInfo>,
    /// Visible top segments per window, parallel to `windows`.
    segments: Vec<Vec<(i32, i32)>>,
    piles: Vec<Pile>,
    scratch_cuts: Vec<(i32, i32)>,
    cursor: Option<[f32; 2]>,
    lightning_enabled: bool,
    reduce_motion: bool,
    lightning_cooldown: f32,
    lightning_alpha: f32,
}

impl Scene {
    pub fn new(width: f32, height: f32, seed: u32) -> Self {
        Self {
            width,
            height,
            intensity: Intensity::Low,
            rng: Rng::new(seed),
            pools: [None, None, None, None, None, None],
            windows: Vec::new(),
            segments: Vec::new(),
            piles: Vec::new(),
            scratch_cuts: Vec::new(),
            cursor: None,
            lightning_enabled: false,
            reduce_motion: false,
            lightning_cooldown: LIGHTNING_COOLDOWN_SECS,
            lightning_alpha: 0.0,
        }
    }

    /// Update the stationary cursor position (in overlay-local pixels) for
    /// firefly attraction. Pass `None` when the cursor is moving or unknown.
    pub fn set_cursor(&mut self, cursor: Option<[f32; 2]>) {
        self.cursor = cursor;
    }

    /// Enable or disable subtle rain lightning (always off when
    /// `reduce_motion` is true).
    pub fn set_lightning(&mut self, enabled: bool) {
        self.lightning_enabled = enabled;
        if !enabled || self.reduce_motion {
            self.lightning_alpha = 0.0;
        }
    }

    /// Inform the scene of the OS "Reduce motion" setting.
    pub fn set_reduce_motion(&mut self, reduce: bool) {
        self.reduce_motion = reduce;
        if reduce {
            self.lightning_alpha = 0.0;
        }
    }

    /// Current subtle lightning flash alpha (0.0 when inactive).
    pub fn lightning_alpha(&self) -> f32 {
        self.lightning_alpha
    }

    pub fn intensity(&self) -> Intensity {
        self.intensity
    }

    /// Change density; enabled pools grow or shrink immediately.
    pub fn set_intensity(&mut self, intensity: Intensity) {
        if self.intensity == intensity {
            return;
        }
        let capacity = intensity.capacity();
        let shrinking = capacity < self.intensity.capacity();
        self.intensity = intensity;
        if shrinking {
            // Slots disappear: slide off first so no particle stays piled.
            for pile in std::mem::take(&mut self.piles) {
                self.release_pile(&pile);
            }
        }
        for (i, slot) in self.pools.iter_mut().enumerate() {
            let Some(pool) = slot else { continue };
            let weather = Weather::ALL[i];
            if pool.particles.len() < capacity {
                while pool.particles.len() < capacity {
                    let p = weather::spawn(weather, &mut self.rng, self.width, self.height, true);
                    pool.particles.push(p);
                }
            } else {
                pool.particles.truncate(capacity);
            }
        }
    }

    pub fn is_enabled(&self, weather: Weather) -> bool {
        self.pools[weather.index()].is_some()
    }

    /// Enable or disable one weather effect.
    pub fn set_enabled(&mut self, weather: Weather, enabled: bool) {
        let slot = &mut self.pools[weather.index()];
        match (enabled, slot.is_some()) {
            (true, false) => {
                *slot = Some(Pool::new(
                    weather,
                    self.intensity.capacity(),
                    &mut self.rng,
                    self.width,
                    self.height,
                ));
            }
            (false, true) => {
                *slot = None;
                if weather == Weather::Snow {
                    self.piles.clear();
                }
            }
            _ => {}
        }
    }

    pub fn enabled_count(&self) -> usize {
        self.pools.iter().filter(|p| p.is_some()).count()
    }

    /// Replace the window snapshot. Moved or closed windows slide their snow
    /// off; visible segments are recomputed from the z-order.
    pub fn set_windows(&mut self, windows: &[WindowInfo]) {
        // Slide-off: any pile that is gone or moved releases its snow.
        for pile in std::mem::take(&mut self.piles) {
            if windows
                .iter()
                .any(|w| w.id == pile.id && w.rect == pile.rect)
            {
                self.piles.push(pile);
            } else {
                self.release_pile(&pile);
            }
        }

        self.windows.clear();
        self.windows.extend_from_slice(windows);

        // Visible top segments: the window's x-range minus every window above
        // it that covers its top edge line.
        self.segments.clear();
        for i in 0..self.windows.len() {
            let win = self.windows[i];
            self.scratch_cuts.clear();
            for above in &self.windows[..i] {
                if win.rect.covers_top_edge(&above.rect) {
                    if let Some(overlap) = win.rect.horizontal_overlap(&above.rect) {
                        self.scratch_cuts.push(overlap);
                    }
                }
            }
            let mut segs = Vec::new();
            geom::subtract_intervals(
                (win.rect.left(), win.rect.right()),
                &self.scratch_cuts,
                &mut segs,
            );
            self.segments.push(segs);
        }

        // Create piles for new windows.
        for win in &self.windows {
            if !self.piles.iter().any(|p| p.id == win.id) {
                self.piles.push(Pile {
                    id: win.id,
                    rect: win.rect,
                    map: HeightMap::new(win.rect.left() as f32, win.rect.width as f32),
                    slots: Vec::new(),
                });
            }
        }
    }

    /// Falling snow back into the pool at the pile's location.
    fn release_pile(&mut self, pile: &Pile) {
        let Some(pool) = self.pools[Weather::Snow.index()].as_mut() else {
            return;
        };
        for &(slot, bin) in &pile.slots {
            if let Some(p) = pool.particles.get_mut(slot) {
                p.piled = false;
                p.pos[0] = pile.map.bin_center(bin as usize);
                p.pos[1] = pile.rect.top() as f32 - 4.0;
                p.phase = 0.0;
            }
        }
    }

    pub fn piled_count(&self) -> usize {
        self.piles.iter().map(|p| p.slots.len()).sum()
    }

    /// Height (in pixels) of the pile at `x` on the given window, for tests
    /// and the debug overlay.
    pub fn pile_height(&self, window_id: u64, x: f32) -> f32 {
        self.piles
            .iter()
            .find(|p| p.id == window_id)
            .and_then(|p| p.map.bin_at(x).map(|bin| p.map.height(bin)))
            .unwrap_or(0.0)
    }

    pub fn windows(&self) -> &[WindowInfo] {
        &self.windows
    }

    pub fn visible_segments(&self, index: usize) -> &[(i32, i32)] {
        self.segments
            .get(index)
            .map(|s| s.as_slice())
            .unwrap_or(&[])
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width.max(1.0);
        self.height = height.max(1.0);
        // Geometry changed: slide off existing piles so no particle stays
        // stuck with `piled == true` forever.
        for pile in std::mem::take(&mut self.piles) {
            self.release_pile(&pile);
        }
        self.windows.clear();
        self.segments.clear();
        for (i, slot) in self.pools.iter_mut().enumerate() {
            let Some(pool) = slot else { continue };
            let weather = Weather::ALL[i];
            for p in &mut pool.particles {
                if p.pos[0] > self.width + 40.0 || p.pos[1] > self.height + 20.0 {
                    *p = weather::spawn(weather, &mut self.rng, self.width, self.height, true);
                } else {
                    p.pos[0] = p.pos[0].clamp(-40.0, self.width + 40.0);
                    p.pos[1] = p.pos[1].clamp(-100.0, self.height + 20.0);
                }
            }
            pool.splashes
                .retain(|s| s.pos[0] <= self.width + 40.0 && s.pos[1] <= self.height + 40.0);
        }
    }

    /// One fixed simulation step for every enabled effect.
    pub fn update(&mut self, dt: f32) {
        let rain_on = self.pools[Weather::Rain.index()].is_some();
        if self.lightning_enabled && !self.reduce_motion && rain_on {
            self.lightning_cooldown -= dt;
            if self.lightning_cooldown <= 0.0 {
                self.lightning_alpha = LIGHTNING_MAX_ALPHA;
                self.lightning_cooldown = LIGHTNING_COOLDOWN_SECS + self.rng.range(0.0, 20.0);
            }
        }
        if self.lightning_alpha > 0.0 {
            self.lightning_alpha = (self.lightning_alpha - dt * 0.45).max(0.0);
        }

        let cursor = self.cursor;
        for (i, slot) in self.pools.iter_mut().enumerate() {
            let Some(pool) = slot else { continue };
            let weather = Weather::ALL[i];
            let Pool {
                particles,
                splashes,
                splash_cursor,
            } = pool;
            for (index, p) in particles.iter_mut().enumerate() {
                if p.piled {
                    continue;
                }
                let y_before = p.pos[1];
                match weather::step(weather, p, dt, self.width, self.height, cursor) {
                    StepResult::Alive => {
                        if weather == Weather::Snow {
                            let landing = snow_landing(
                                &self.windows,
                                &self.segments,
                                p.pos[0],
                                y_before,
                                p.pos[1],
                            );
                            if let Some((win_index, bin)) = landing {
                                let win = self.windows[win_index];
                                let cap_ok = self
                                    .piles
                                    .iter_mut()
                                    .find(|pl| pl.id == win.id)
                                    .is_some_and(|pl| {
                                        if pl.map.deposit(bin, 1.0) {
                                            pl.slots.push((index, bin as u32));
                                            true
                                        } else {
                                            false
                                        }
                                    });
                                if cap_ok {
                                    p.piled = true;
                                }
                            }
                        }
                    }
                    StepResult::Respawn => {
                        *p = weather::spawn(weather, &mut self.rng, self.width, self.height, false);
                    }
                    StepResult::Splash => {
                        let impact_x = p.pos[0];
                        *p = weather::spawn(weather, &mut self.rng, self.width, self.height, false);
                        let splash = weather::spawn_splash(&mut self.rng, impact_x, self.height);
                        if splashes.len() < SPLASH_CAPACITY {
                            splashes.push(splash);
                        } else {
                            splashes[*splash_cursor] = splash;
                            *splash_cursor = (*splash_cursor + 1) % SPLASH_CAPACITY;
                        }
                    }
                    StepResult::Burst => {
                        let (bx, by) = (p.pos[0], p.pos[1]);
                        *p = weather::spawn(weather, &mut self.rng, self.width, self.height, false);
                        for _ in 0..8 {
                            let spark = weather::spawn_spark(&mut self.rng, bx, by);
                            if splashes.len() < SPARK_CAPACITY {
                                splashes.push(spark);
                            } else {
                                splashes[*splash_cursor] = spark;
                                *splash_cursor = (*splash_cursor + 1) % SPARK_CAPACITY;
                            }
                        }
                    }
                }
            }
            for splash in splashes.iter_mut() {
                if weather == Weather::Starfall {
                    weather::step_spark(splash, dt);
                } else {
                    weather::step_splash(splash, dt);
                }
            }
            splashes.retain(|s| s.life > 0.0);
        }
    }

    /// Append one sprite per live particle, pile chunk, and subtle lightning
    /// brighten quad.
    pub fn write_sprites(&self, out: &mut Vec<Sprite>) {
        if self.lightning_alpha > 0.0 {
            out.push(Sprite {
                pos: [0.0, 0.0],
                size: [self.width, self.height],
                alpha: self.lightning_alpha,
                variant: crate::sprite::SOLID_VARIANT,
            });
        }
        for slot in self.pools.iter().flatten() {
            for p in &slot.particles {
                if !p.piled {
                    out.push(to_sprite(p));
                }
            }
            for s in &slot.splashes {
                out.push(to_sprite(s));
            }
        }
        for pile in &self.piles {
            let top = pile.rect.top() as f32;
            for (bin, count) in pile.map.iter_nonzero() {
                let x = pile.map.bin_left(bin);
                let height = count * PARTICLE_HEIGHT;
                let chunks = (height / BIN_WIDTH).ceil() as u32;
                for chunk in 0..chunks {
                    let y = top - ((chunk + 1) as f32 * BIN_WIDTH).min(height);
                    out.push(Sprite {
                        pos: [x, y],
                        size: [BIN_WIDTH, BIN_WIDTH],
                        alpha: 0.9,
                        variant: crate::sprite::SOLID_VARIANT,
                    });
                }
            }
        }
    }

    pub fn particle_count(&self) -> usize {
        self.pools
            .iter()
            .flatten()
            .map(|p| p.particles.len() + p.splashes.len())
            .sum()
    }
}

/// Where a snow particle crossing `y_before -> y_after` at `x` should land:
/// the topmost window whose top edge is crossed inside a visible segment.
fn snow_landing(
    windows: &[WindowInfo],
    segments: &[Vec<(i32, i32)>],
    x: f32,
    y_before: f32,
    y_after: f32,
) -> Option<(usize, usize)> {
    for (i, win) in windows.iter().enumerate() {
        let top = win.rect.top() as f32;
        if !(y_before < top && y_after >= top) {
            continue;
        }
        let xi = x as i32;
        let visible = segments
            .get(i)
            .is_some_and(|segs| segs.iter().any(|&(a, b)| (a..b).contains(&xi)));
        if visible {
            let bin = ((x - win.rect.left() as f32) / BIN_WIDTH).max(0.0) as usize;
            return Some((i, bin));
        }
        // Crossed an occluded part of this top: keep falling to lower windows.
    }
    None
}

fn to_sprite(p: &Particle) -> Sprite {
    Sprite {
        pos: p.pos,
        size: [p.size, p.size],
        alpha: p.alpha,
        variant: p.variant,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 640.0;
    const H: f32 = 480.0;
    const DT: f32 = 1.0 / 30.0;

    fn scene_with_all(seed: u32) -> Scene {
        let mut scene = Scene::new(W, H, seed);
        for weather in Weather::ALL {
            scene.set_enabled(weather, true);
        }
        scene
    }

    fn window(id: u64, x: i32, y: i32, w: u32, h: u32) -> WindowInfo {
        WindowInfo {
            id,
            rect: RectI::new(x, y, w, h),
        }
    }

    #[test]
    fn deterministic_for_same_seed_and_operations() {
        let mut a = scene_with_all(99);
        let mut b = scene_with_all(99);
        let wins = [window(1, 50, 200, 400, 200)];
        a.set_windows(&wins);
        b.set_windows(&wins);
        for _ in 0..120 {
            a.update(DT);
            b.update(DT);
        }
        let (mut sa, mut sb) = (Vec::new(), Vec::new());
        a.write_sprites(&mut sa);
        b.write_sprites(&mut sb);
        assert_eq!(sa, sb);
    }

    #[test]
    fn intensity_controls_pool_capacity() {
        let mut scene = Scene::new(W, H, 1);
        scene.set_enabled(Weather::Snow, true);
        assert_eq!(scene.particle_count(), Intensity::Low.capacity());
        scene.set_intensity(Intensity::High);
        assert_eq!(scene.particle_count(), Intensity::High.capacity());
        scene.set_intensity(Intensity::Low);
        assert_eq!(scene.particle_count(), Intensity::Low.capacity());
    }

    #[test]
    fn disabled_effects_produce_no_sprites() {
        let scene = Scene::new(W, H, 1);
        let mut out = Vec::new();
        scene.write_sprites(&mut out);
        assert!(out.is_empty());
        assert_eq!(scene.enabled_count(), 0);
    }

    #[test]
    fn multiple_effects_coexist() {
        let scene = scene_with_all(5);
        assert_eq!(scene.enabled_count(), Weather::COUNT);
        let mut out = Vec::new();
        scene.write_sprites(&mut out);
        assert_eq!(out.len(), Weather::COUNT * Intensity::Low.capacity());
    }

    #[test]
    fn lightning_is_off_by_default_and_respects_reduce_motion() {
        let mut scene = Scene::new(W, H, 42);
        scene.set_enabled(Weather::Rain, true);
        for _ in 0..1200 {
            scene.update(DT);
            assert_eq!(scene.lightning_alpha(), 0.0);
        }
        scene.set_lightning(true);
        scene.set_reduce_motion(true);
        for _ in 0..1200 {
            scene.update(DT);
            assert_eq!(scene.lightning_alpha(), 0.0);
        }
    }

    #[test]
    fn rain_splashes_appear_and_expire() {
        let mut scene = Scene::new(W, H, 7);
        scene.set_enabled(Weather::Rain, true);
        let mut saw_splash = false;
        for _ in 0..60 {
            scene.update(DT);
            if scene.particle_count() > Intensity::Low.capacity() {
                saw_splash = true;
            }
        }
        assert!(saw_splash, "no splash was ever alive");
        assert!(scene.particle_count() <= Intensity::Low.capacity() + SPLASH_CAPACITY);
    }

    #[test]
    fn particles_stay_in_bounds_and_finite() {
        let mut scene = scene_with_all(11);
        scene.set_intensity(Intensity::Medium);
        for _ in 0..600 {
            scene.update(DT);
        }
        let mut out = Vec::new();
        scene.write_sprites(&mut out);
        for s in &out {
            assert!(s.pos[0].is_finite() && s.pos[1].is_finite());
            assert!(
                (-40.0..=W + 40.0).contains(&s.pos[0]),
                "x out of bounds: {}",
                s.pos[0]
            );
            assert!(
                (-100.0..=H + 40.0).contains(&s.pos[1]),
                "y out of bounds: {}",
                s.pos[1]
            );
            assert!((0.0..=1.0).contains(&s.alpha));
            assert!(s.size[0] > 0.0 && s.size[1] > 0.0);
        }
    }

    #[test]
    fn resize_recycles_out_of_bounds_particles() {
        let mut scene = scene_with_all(3);
        scene.resize(200.0, 120.0);
        for _ in 0..30 {
            scene.update(DT);
        }
        let mut out = Vec::new();
        scene.write_sprites(&mut out);
        for s in &out {
            assert!(s.pos[0] <= 240.0 && s.pos[1] <= 160.0);
        }
    }

    #[test]
    fn snow_piles_on_a_window_top() {
        let mut scene = Scene::new(W, H, 21);
        scene.set_enabled(Weather::Snow, true);
        let win = window(1, 0, 200, W as u32, 200);
        scene.set_windows(&[win]);
        for _ in 0..300 {
            scene.update(DT);
        }
        assert!(scene.piled_count() > 0, "no snow settled");
        assert!(scene.pile_height(1, W / 2.0) > 0.0);
    }

    #[test]
    fn moving_a_window_slides_its_snow_off() {
        let mut scene = Scene::new(W, H, 22);
        scene.set_enabled(Weather::Snow, true);
        let win = window(1, 0, 200, W as u32, 200);
        scene.set_windows(&[win]);
        for _ in 0..300 {
            scene.update(DT);
        }
        let piled = scene.piled_count();
        assert!(piled > 0);
        // The window moved: same id, new rect.
        scene.set_windows(&[window(1, 10, 220, W as u32, 200)]);
        assert_eq!(scene.piled_count(), 0, "pile should slide off on move");
        // All particles are falling again.
        let mut out = Vec::new();
        scene.write_sprites(&mut out);
        assert_eq!(out.len(), Intensity::Low.capacity());
    }

    #[test]
    fn closing_a_window_slides_its_snow_off() {
        let mut scene = Scene::new(W, H, 23);
        scene.set_enabled(Weather::Snow, true);
        scene.set_windows(&[window(1, 0, 200, W as u32, 200)]);
        for _ in 0..300 {
            scene.update(DT);
        }
        assert!(scene.piled_count() > 0);
        scene.set_windows(&[]);
        assert_eq!(scene.piled_count(), 0);
    }

    #[test]
    fn resize_releases_piled_snow_particles() {
        let mut scene = Scene::new(W, H, 29);
        scene.set_enabled(Weather::Snow, true);
        scene.set_windows(&[window(1, 0, 200, W as u32, 200)]);
        for _ in 0..300 {
            scene.update(DT);
        }
        assert!(scene.piled_count() > 0);
        scene.resize(320.0, 240.0);
        assert_eq!(scene.piled_count(), 0);
        let mut out = Vec::new();
        scene.write_sprites(&mut out);
        assert_eq!(
            out.len(),
            Intensity::Low.capacity(),
            "all particles must return to the falling pool on resize"
        );
    }

    #[test]
    fn occluded_segments_receive_no_snow() {
        let mut scene = Scene::new(W, H, 24);
        scene.set_enabled(Weather::Snow, true);
        // Lower window spans the full width; an upper window covers its left
        // half at the top edge.
        let lower = window(1, 0, 300, W as u32, 150);
        let upper = window(2, 0, 100, 320, 400);
        scene.set_windows(&[upper, lower]);
        for _ in 0..600 {
            scene.update(DT);
        }
        // Nothing settles on the lower window's covered left half.
        assert_eq!(scene.pile_height(1, 100.0), 0.0);
        assert!(scene.pile_height(1, 500.0) > 0.0);
        // The upper window (nothing above it) piles everywhere.
        assert!(scene.pile_height(2, 100.0) > 0.0);
    }

    #[test]
    fn particle_accounting_is_conserved() {
        let mut scene = Scene::new(W, H, 25);
        scene.set_enabled(Weather::Snow, true);
        scene.set_windows(&[window(1, 0, 200, W as u32, 200)]);
        for _ in 0..300 {
            scene.update(DT);
        }
        let piled = scene.piled_count();
        assert!(piled > 0);
        let pool_len = scene.particle_count();
        assert_eq!(
            pool_len,
            Intensity::Low.capacity(),
            "pool size must not change"
        );
        // Every piled particle still occupies a pool slot.
        let mut out = Vec::new();
        scene.write_sprites(&mut out);
        let falling = out
            .iter()
            .filter(|s| s.variant != crate::sprite::SOLID_VARIANT)
            .count();
        let pile_chunks = out.len() - falling;
        assert_eq!(falling + piled, Intensity::Low.capacity());
        assert!(pile_chunks > 0);
    }

    #[test]
    fn visible_segments_follow_z_order() {
        let mut scene = Scene::new(W, H, 1);
        scene.set_windows(&[
            WindowInfo {
                id: 1,
                rect: RectI::new(0, 50, 800, 300),
            },
            WindowInfo {
                id: 2,
                rect: RectI::new(100, 100, 400, 200),
            },
            WindowInfo {
                id: 3,
                rect: RectI::new(50, 400, 200, 100),
            },
        ]);
        // Topmost window: nothing above it.
        assert_eq!(scene.visible_segments(0), &[(0, 800)]);
        // Window 2's top edge is fully covered by window 1.
        assert_eq!(scene.visible_segments(1), &[]);
        // Window 3's top edge is not covered by either window above it.
        assert_eq!(scene.visible_segments(2), &[(50, 250)]);
    }

    use proptest::prelude::*;

    proptest! {
        #[test]
        fn visible_segments_are_sorted_disjoint_subsets(
            rects in prop::collection::vec((any::<i16>(), any::<i16>(), 1u16..1200, 1u16..800), 1..6)
        ) {
            let infos: Vec<WindowInfo> = rects.iter().enumerate().map(|(i, &(x, y, w, h))| WindowInfo {
                id: i as u64,
                rect: RectI::new(x as i32, y as i32, w as u32, h as u32),
            }).collect();
            let mut scene = Scene::new(2000.0, 1200.0, 1);
            scene.set_windows(&infos);
            for (i, win) in infos.iter().enumerate() {
                let segments = scene.visible_segments(i);
                for pair in segments.windows(2) {
                    prop_assert!(pair[0].1 <= pair[1].0, "segments overlap: {:?}", segments);
                }
                for &(a, b) in segments {
                    prop_assert!(a < b);
                    prop_assert!(a >= win.rect.left() && b <= win.rect.right());
                }
            }
        }

        #[test]
        fn particle_accounting_is_conserved_for_any_duration(steps in 1u16..300) {
            let mut scene = Scene::new(W, H, 7);
            scene.set_enabled(Weather::Snow, true);
            scene.set_windows(&[window(1, 0, 200, W as u32, 200)]);
            for _ in 0..steps {
                scene.update(DT);
            }
            let piled = scene.piled_count();
            let mut out = Vec::new();
            scene.write_sprites(&mut out);
            let falling = out
                .iter()
                .filter(|s| s.variant != crate::sprite::SOLID_VARIANT)
                .count();
            prop_assert_eq!(falling + piled, Intensity::Low.capacity());
        }
    }
}
