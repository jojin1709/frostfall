//! Scene: fixed-capacity particle pools per enabled weather effect.
//!
//! Every pool has a fixed size and recycles slots (falling particles respawn at
//! the top, rain splashes live in a bounded ring). Nothing allocates per frame
//! once the pools exist, and the whole scene is deterministic for a given seed.

use crate::rng::Rng;
use crate::sprite::Sprite;
use crate::weather::{self, Particle, StepResult, Weather};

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

/// All particle pools of one overlay window.
pub struct Scene {
    width: f32,
    height: f32,
    intensity: Intensity,
    rng: Rng,
    pools: [Option<Pool>; 3],
}

impl Scene {
    pub fn new(width: f32, height: f32, seed: u32) -> Self {
        Self {
            width,
            height,
            intensity: Intensity::Low,
            rng: Rng::new(seed),
            pools: [None, None, None],
        }
    }

    pub fn intensity(&self) -> Intensity {
        self.intensity
    }

    /// Change density; enabled pools grow or shrink immediately.
    pub fn set_intensity(&mut self, intensity: Intensity) {
        if self.intensity == intensity {
            return;
        }
        self.intensity = intensity;
        let capacity = intensity.capacity();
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
            (false, true) => *slot = None,
            _ => {}
        }
    }

    pub fn enabled_count(&self) -> usize {
        self.pools.iter().filter(|p| p.is_some()).count()
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width.max(1.0);
        self.height = height.max(1.0);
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
        for (i, slot) in self.pools.iter_mut().enumerate() {
            let Some(pool) = slot else { continue };
            let weather = Weather::ALL[i];
            let Pool {
                particles,
                splashes,
                splash_cursor,
            } = pool;
            for p in particles.iter_mut() {
                match weather::step(weather, p, dt, self.width, self.height) {
                    StepResult::Alive => {}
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
                }
            }
            for splash in splashes.iter_mut() {
                weather::step_splash(splash, dt);
            }
            splashes.retain(|s| s.life > 0.0);
        }
    }

    /// Append one sprite per live particle.
    pub fn write_sprites(&self, out: &mut Vec<Sprite>) {
        for slot in self.pools.iter().flatten() {
            for p in &slot.particles {
                out.push(to_sprite(p));
            }
            for s in &slot.splashes {
                out.push(to_sprite(s));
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

fn to_sprite(p: &Particle) -> Sprite {
    Sprite {
        pos: p.pos,
        size: p.size,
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

    #[test]
    fn deterministic_for_same_seed_and_operations() {
        let mut a = scene_with_all(99);
        let mut b = scene_with_all(99);
        for _ in 0..120 {
            a.update(DT);
            b.update(DT);
        }
        let mut sa = Vec::new();
        let mut sb = Vec::new();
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
        assert_eq!(scene.enabled_count(), 3);
        let mut out = Vec::new();
        scene.write_sprites(&mut out);
        assert_eq!(out.len(), 3 * Intensity::Low.capacity());
    }

    #[test]
    fn rain_splashes_appear_and_expire() {
        let mut scene = Scene::new(W, H, 7);
        scene.set_enabled(Weather::Rain, true);
        // Run a while: drops hit the ground and splashes accumulate briefly.
        let mut saw_splash = false;
        for _ in 0..60 {
            scene.update(DT);
            if scene.particle_count() > Intensity::Low.capacity() {
                saw_splash = true;
            }
        }
        assert!(saw_splash, "no splash was ever alive");
        // Splash count is bounded by the ring capacity.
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
            assert!(s.size > 0.0);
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
}
