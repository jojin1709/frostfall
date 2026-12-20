//! Temporary particle field for the Phase 1 spike.
//!
//! Phase 2 moves this into `crates/sim` with the full weather behaviors,
//! window-top height maps and occlusion clipping. Kept deterministic here:
//! seeded RNG, fixed timestep, no OS or GPU dependencies.

use crate::atlas::Atlas;
use crate::renderer::Instance;

/// Deterministic 32-bit xorshift RNG (seeded, zero dependencies).
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0x9E37_79B9 } else { seed })
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Uniform in `[0, 1)`.
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

/// One falling snow particle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub drift: f32,
    pub phase: f32,
    pub size: f32,
    pub alpha: f32,
    pub variant: u32,
}

fn spawn(rng: &mut Rng, width: f32, height: f32, anywhere: bool) -> Particle {
    Particle {
        x: rng.range(0.0, width),
        y: if anywhere {
            rng.range(0.0, height)
        } else {
            -rng.range(4.0, 40.0)
        },
        vy: rng.range(30.0, 130.0),
        drift: rng.range(-12.0, 12.0),
        phase: rng.range(0.0, std::f32::consts::TAU),
        size: rng.range(4.0, 12.0),
        alpha: rng.range(0.35, 0.9),
        variant: rng.next_u32() % 3,
    }
}

/// Fixed-timestep accumulator: turns a measured `dt` into whole simulation steps.
#[derive(Clone, Debug)]
pub struct FixedTimestep {
    pub step: f32,
    acc: f32,
    max_steps: u32,
}

impl FixedTimestep {
    pub fn new(hz: f32, max_steps: u32) -> Self {
        Self {
            step: 1.0 / hz,
            acc: 0.0,
            max_steps,
        }
    }

    /// How many fixed steps to run for this frame (capped at `max_steps`).
    pub fn advance(&mut self, dt: f32) -> u32 {
        self.acc = (self.acc + dt.max(0.0)).min(self.step * self.max_steps as f32);
        let mut steps = 0;
        while self.acc >= self.step && steps < self.max_steps {
            self.acc -= self.step;
            steps += 1;
        }
        steps
    }
}

/// A fixed-size pool of falling snow particles.
pub struct ParticleField {
    pub particles: Vec<Particle>,
    rng: Rng,
    width: f32,
    height: f32,
}

impl ParticleField {
    pub fn new(count: usize, width: f32, height: f32, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let particles = (0..count)
            .map(|_| spawn(&mut rng, width, height, true))
            .collect();
        Self {
            particles,
            rng,
            width,
            height,
        }
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width;
        self.height = height;
        for p in &mut self.particles {
            p.x = p.x.clamp(0.0, width.max(1.0));
            p.y = p.y.clamp(-100.0, height);
        }
    }

    /// One fixed simulation step.
    pub fn update(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.phase += dt * 1.5;
            p.x += (p.drift + p.phase.sin() * 8.0) * dt;
            p.y += p.vy * dt;
            if p.y > self.height + 20.0 || p.x < -40.0 || p.x > self.width + 40.0 {
                *p = spawn(&mut self.rng, self.width, self.height, false);
            }
        }
    }

    /// Append one quad instance per particle.
    pub fn write_instances(&self, atlas: &Atlas, out: &mut Vec<Instance>) {
        for p in &self.particles {
            out.push(Instance {
                pos: [p.x, p.y],
                size: p.size,
                alpha: p.alpha,
                uv: atlas.snow_uv(p.variant),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 640.0;
    const H: f32 = 480.0;

    #[test]
    fn rng_is_deterministic_per_seed() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        let mut c = Rng::new(7);
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
        assert_ne!(Rng::new(42).next_u32(), c.next_u32());
    }

    #[test]
    fn rng_f32_stays_in_unit_range() {
        let mut rng = Rng::new(3);
        for _ in 0..10_000 {
            let v = rng.next_f32();
            assert!((0.0..1.0).contains(&v), "out of range: {v}");
        }
    }

    #[test]
    fn fixed_timestep_accumulates_fractional_frames() {
        let mut ts = FixedTimestep::new(30.0, 4);
        assert_eq!(ts.advance(1.0 / 30.0), 1);
        assert_eq!(ts.advance(0.5 / 30.0), 0);
        assert_eq!(ts.advance(0.5 / 30.0), 1);
        // A huge stall is capped at max_steps.
        assert_eq!(ts.advance(10.0), 4);
        // Negative dt is ignored.
        assert_eq!(ts.advance(-1.0), 0);
    }

    #[test]
    fn field_is_deterministic_for_same_seed() {
        let mut a = ParticleField::new(200, W, H, 1234);
        let mut b = ParticleField::new(200, W, H, 1234);
        for _ in 0..100 {
            a.update(1.0 / 30.0);
            b.update(1.0 / 30.0);
        }
        assert_eq!(a.particles, b.particles);
    }

    #[test]
    fn particles_stay_in_bounds_after_update() {
        let mut field = ParticleField::new(500, W, H, 99);
        for _ in 0..1000 {
            field.update(1.0 / 30.0);
            for p in &field.particles {
                assert!(p.y <= H + 20.0, "particle below wrap threshold: {}", p.y);
                assert!(
                    (-40.0..=W + 40.0).contains(&p.x),
                    "particle out of x bounds: {}",
                    p.x
                );
                assert!((0.0..=1.0).contains(&p.alpha));
            }
        }
    }

    #[test]
    fn write_instances_matches_particle_count() {
        let atlas = Atlas::new();
        let field = ParticleField::new(64, W, H, 7);
        let mut out = Vec::new();
        field.write_instances(&atlas, &mut out);
        assert_eq!(out.len(), 64);
        for inst in &out {
            assert!(inst.size > 0.0);
            assert!(inst.alpha > 0.0);
        }
    }
}
