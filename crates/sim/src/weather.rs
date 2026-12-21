//! Weather behaviors: snow, sakura petals, rain with splashes, autumn leaves,
//! starfall meteors with sparks, and fireflies attracted to a still cursor.
//!
//! Every behavior is a pure function over a particle, so the whole simulation
//! stays deterministic and unit-testable.

use crate::rng::Rng;

pub const VARIANT_SNOW: u32 = 0; // 0..=2
pub const VARIANT_PETAL: u32 = 3; // 3..=4
pub const VARIANT_RAIN: u32 = 5;
pub const VARIANT_SPLASH: u32 = 6;
// 7 is SOLID_VARIANT (white)
// 8..=11 are snowman cells
pub const VARIANT_LEAF: u32 = 12;
pub const VARIANT_STAR: u32 = 13;
pub const VARIANT_FIREFLY: u32 = 14;
pub const VARIANT_SPARK: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weather {
    Snow,
    Sakura,
    Rain,
    Leaves,
    Starfall,
    Fireflies,
}

impl Weather {
    pub const COUNT: usize = 6;
    pub const ALL: [Weather; 6] = [
        Weather::Snow,
        Weather::Sakura,
        Weather::Rain,
        Weather::Leaves,
        Weather::Starfall,
        Weather::Fireflies,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Weather::Snow => "Snow",
            Weather::Sakura => "Sakura",
            Weather::Rain => "Rain",
            Weather::Leaves => "Autumn Leaves",
            Weather::Starfall => "Starfall",
            Weather::Fireflies => "Fireflies",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Weather::Snow => 0,
            Weather::Sakura => 1,
            Weather::Rain => 2,
            Weather::Leaves => 3,
            Weather::Starfall => 4,
            Weather::Fireflies => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Particle {
    pub pos: [f32; 2],
    pub vy: f32,
    pub drift: f32,
    pub phase: f32,
    pub size: f32,
    pub alpha: f32,
    pub variant: u32,
    /// Remaining lifetime in seconds; `f32::INFINITY` for falling particles.
    pub life: f32,
    /// Settled on a window top: the pile owns this slot until it slides off.
    pub piled: bool,
}

pub(crate) enum StepResult {
    Alive,
    /// Recycle at the top (left the screen).
    Respawn,
    /// Rain hit the ground: recycle and spawn a splash at `pos`.
    Splash,
    /// Starfall meteor burned out: recycle and spawn sparks at `pos`.
    Burst,
}

/// A fresh falling/floating particle for `weather`.
pub(crate) fn spawn(
    weather: Weather,
    rng: &mut Rng,
    width: f32,
    height: f32,
    anywhere: bool,
) -> Particle {
    let w = width.max(1.0);
    let h = height.max(1.0);
    let y = if anywhere {
        rng.range(0.0, h)
    } else {
        -rng.range(4.0, 40.0)
    };
    match weather {
        Weather::Snow => Particle {
            pos: [rng.range(0.0, w), y],
            vy: rng.range(30.0, 130.0),
            drift: rng.range(-12.0, 12.0),
            phase: rng.range(0.0, std::f32::consts::TAU),
            size: rng.range(4.0, 12.0),
            alpha: rng.range(0.35, 0.9),
            variant: VARIANT_SNOW + rng.next_u32() % 3,
            life: f32::INFINITY,
            piled: false,
        },
        Weather::Sakura => Particle {
            pos: [rng.range(0.0, w), y],
            vy: rng.range(18.0, 55.0),
            drift: rng.range(-20.0, 20.0),
            phase: rng.range(0.0, std::f32::consts::TAU),
            size: rng.range(10.0, 20.0),
            alpha: rng.range(0.5, 0.95),
            variant: VARIANT_PETAL + rng.next_u32() % 2,
            life: f32::INFINITY,
            piled: false,
        },
        Weather::Rain => Particle {
            pos: [rng.range(0.0, w), y],
            vy: rng.range(450.0, 900.0),
            drift: rng.range(-30.0, -5.0),
            phase: 0.0,
            size: rng.range(8.0, 14.0),
            alpha: rng.range(0.25, 0.5),
            variant: VARIANT_RAIN,
            life: f32::INFINITY,
            piled: false,
        },
        Weather::Leaves => Particle {
            pos: [rng.range(0.0, w), y],
            vy: rng.range(24.0, 68.0),
            drift: rng.range(-26.0, 26.0),
            phase: rng.range(0.0, std::f32::consts::TAU),
            size: rng.range(10.0, 18.0),
            alpha: rng.range(0.65, 0.95),
            variant: VARIANT_LEAF,
            life: f32::INFINITY,
            piled: false,
        },
        Weather::Starfall => Particle {
            pos: [rng.range(w * 0.15, w), rng.range(-40.0, h * 0.35)],
            vy: rng.range(220.0, 380.0),
            drift: rng.range(-420.0, -240.0),
            phase: rng.range(0.45, 0.95), // burst height factor
            size: rng.range(10.0, 18.0),
            alpha: rng.range(0.7, 0.98),
            variant: VARIANT_STAR,
            life: f32::INFINITY,
            piled: false,
        },
        Weather::Fireflies => Particle {
            pos: [rng.range(0.0, w), rng.range(0.0, h)],
            vy: rng.range(-18.0, 18.0),
            drift: rng.range(-18.0, 18.0),
            phase: rng.range(0.0, std::f32::consts::TAU),
            size: rng.range(8.0, 14.0),
            alpha: rng.range(0.25, 0.85),
            variant: VARIANT_FIREFLY,
            life: f32::INFINITY,
            piled: false,
        },
    }
}

/// Advance one particle by one fixed step.
pub(crate) fn step(
    weather: Weather,
    p: &mut Particle,
    dt: f32,
    width: f32,
    height: f32,
    cursor: Option<[f32; 2]>,
) -> StepResult {
    match weather {
        Weather::Snow | Weather::Sakura | Weather::Leaves => {
            let sway = match weather {
                Weather::Leaves => 28.0,
                Weather::Sakura => 22.0,
                _ => 8.0,
            };
            let freq = if weather == Weather::Leaves { 2.0 } else { 1.5 };
            p.phase += dt * freq;
            p.pos[0] += (p.drift + p.phase.sin() * sway) * dt;
            p.pos[1] += p.vy * dt;
            if p.pos[1] > height + 20.0 || p.pos[0] < -40.0 || p.pos[0] > width + 40.0 {
                StepResult::Respawn
            } else {
                StepResult::Alive
            }
        }
        Weather::Rain => {
            p.pos[0] += p.drift * dt;
            p.pos[1] += p.vy * dt;
            if p.pos[1] > height {
                StepResult::Splash
            } else if p.pos[0] < -40.0 || p.pos[0] > width + 40.0 {
                StepResult::Respawn
            } else {
                StepResult::Alive
            }
        }
        Weather::Starfall => {
            p.pos[0] += p.drift * dt;
            p.pos[1] += p.vy * dt;
            if p.pos[1] >= height * p.phase || p.pos[0] < 0.0 || p.pos[1] > height + 20.0 {
                StepResult::Burst
            } else {
                StepResult::Alive
            }
        }
        Weather::Fireflies => {
            p.phase += dt * 3.0;
            // Gentle attraction toward a stationary cursor when present.
            if let Some([cx, cy]) = cursor {
                let dx = cx - p.pos[0];
                let dy = cy - p.pos[1];
                let dist = (dx * dx + dy * dy).sqrt().max(24.0);
                let pull = 28.0 / dist.sqrt();
                p.drift = (p.drift + dx / dist * pull * dt).clamp(-40.0, 40.0);
                p.vy = (p.vy + dy / dist * pull * dt).clamp(-40.0, 40.0);
            } else {
                p.drift *= 0.992;
                p.vy *= 0.992;
            }
            p.pos[0] = (p.pos[0] + (p.drift + p.phase.sin() * 10.0) * dt).clamp(0.0, width);
            p.pos[1] = (p.pos[1] + (p.vy + p.phase.cos() * 10.0) * dt).clamp(0.0, height);
            p.alpha = 0.25 + (p.phase.sin() * 0.5 + 0.5) * 0.65;
            StepResult::Alive
        }
    }
}

/// A short-lived splash at the ground line.
pub(crate) fn spawn_splash(rng: &mut Rng, x: f32, ground: f32) -> Particle {
    Particle {
        pos: [x, ground - 2.0],
        vy: -rng.range(20.0, 90.0),
        drift: rng.range(-50.0, 50.0),
        phase: 0.0,
        size: rng.range(2.0, 4.0),
        alpha: 0.7,
        variant: VARIANT_SPLASH,
        life: rng.range(0.18, 0.35),
        piled: false,
    }
}

/// A short-lived spark emitted when a starfall meteor bursts.
pub(crate) fn spawn_spark(rng: &mut Rng, x: f32, y: f32) -> Particle {
    let angle = rng.range(0.0, std::f32::consts::TAU);
    let speed = rng.range(40.0, 140.0);
    Particle {
        pos: [x, y],
        vy: angle.sin() * speed,
        drift: angle.cos() * speed,
        phase: 0.0,
        size: rng.range(2.5, 5.0),
        alpha: 0.9,
        variant: VARIANT_SPARK,
        life: rng.range(0.25, 0.55),
        piled: false,
    }
}

/// Advance a splash or spark; returns true when it has expired.
pub(crate) fn step_splash(p: &mut Particle, dt: f32) -> bool {
    p.life -= dt;
    if p.life <= 0.0 {
        return true;
    }
    p.vy += 400.0 * dt;
    p.pos[0] += p.drift * dt;
    p.pos[1] += p.vy * dt;
    p.size += 12.0 * dt;
    p.alpha = (p.life * 2.0).clamp(0.0, 0.8);
    false
}

pub(crate) fn step_spark(p: &mut Particle, dt: f32) -> bool {
    p.life -= dt;
    if p.life <= 0.0 {
        return true;
    }
    p.drift *= 0.95;
    p.vy = p.vy * 0.95 + 120.0 * dt;
    p.pos[0] += p.drift * dt;
    p.pos[1] += p.vy * dt;
    p.alpha = (p.life * 1.8).clamp(0.0, 0.9);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng() -> Rng {
        Rng::new(1234)
    }

    #[test]
    fn spawn_stays_inside_the_stage() {
        let mut rng = rng();
        for weather in Weather::ALL {
            for _ in 0..100 {
                let p = spawn(weather, &mut rng, 800.0, 600.0, true);
                assert!((0.0..=800.0).contains(&p.pos[0]));
                assert!((-40.0..=600.0).contains(&p.pos[1]));
                assert!(p.size > 0.0);
                assert!((0.0..=1.0).contains(&p.alpha));
            }
        }
    }

    #[test]
    fn snow_respawns_after_falling_below_the_stage() {
        let mut rng = rng();
        let mut p = spawn(Weather::Snow, &mut rng, 800.0, 600.0, true);
        p.pos[1] = 640.0;
        assert!(matches!(
            step(Weather::Snow, &mut p, 1.0 / 30.0, 800.0, 600.0, None),
            StepResult::Respawn
        ));
    }

    #[test]
    fn rain_reports_a_splash_at_the_ground() {
        let mut rng = rng();
        let mut p = spawn(Weather::Rain, &mut rng, 800.0, 600.0, true);
        p.pos[1] = 599.0;
        assert!(matches!(
            step(Weather::Rain, &mut p, 1.0 / 30.0, 800.0, 600.0, None),
            StepResult::Splash
        ));
    }

    #[test]
    fn starfall_bursts_at_target_height() {
        let mut rng = rng();
        let mut p = spawn(Weather::Starfall, &mut rng, 800.0, 600.0, true);
        p.pos[1] = 600.0;
        assert!(matches!(
            step(Weather::Starfall, &mut p, 1.0 / 30.0, 800.0, 600.0, None),
            StepResult::Burst
        ));
    }

    #[test]
    fn fireflies_are_attracted_to_stationary_cursor() {
        let mut rng = rng();
        let mut p = spawn(Weather::Fireflies, &mut rng, 800.0, 600.0, true);
        p.pos = [100.0, 100.0];
        p.drift = 0.0;
        p.vy = 0.0;
        let d0 = (400.0f32 - p.pos[0]).hypot(300.0 - p.pos[1]);
        for _ in 0..60 {
            let _ = step(
                Weather::Fireflies,
                &mut p,
                1.0 / 30.0,
                800.0,
                600.0,
                Some([400.0, 300.0]),
            );
        }
        let d1 = (400.0f32 - p.pos[0]).hypot(300.0 - p.pos[1]);
        assert!(
            d1 < d0,
            "firefly should move closer to cursor: {d0} -> {d1}"
        );
    }

    #[test]
    fn splash_and_spark_expire() {
        let mut rng = rng();
        let mut s = spawn_splash(&mut rng, 400.0, 600.0);
        let mut steps = 0;
        while !step_splash(&mut s, 1.0 / 30.0) {
            steps += 1;
            assert!(steps < 100);
        }
        let mut sp = spawn_spark(&mut rng, 400.0, 300.0);
        let mut sp_steps = 0;
        while !step_spark(&mut sp, 1.0 / 30.0) {
            sp_steps += 1;
            assert!(sp_steps < 100);
        }
    }

    #[test]
    fn variants_are_weather_specific() {
        let mut rng = rng();
        assert!((VARIANT_SNOW..VARIANT_SNOW + 3)
            .contains(&spawn(Weather::Snow, &mut rng, 100.0, 100.0, true).variant));
        assert!((VARIANT_PETAL..VARIANT_PETAL + 2)
            .contains(&spawn(Weather::Sakura, &mut rng, 100.0, 100.0, true).variant));
        assert_eq!(
            spawn(Weather::Rain, &mut rng, 100.0, 100.0, true).variant,
            VARIANT_RAIN
        );
        assert_eq!(
            spawn(Weather::Leaves, &mut rng, 100.0, 100.0, true).variant,
            VARIANT_LEAF
        );
        assert_eq!(
            spawn(Weather::Starfall, &mut rng, 100.0, 100.0, true).variant,
            VARIANT_STAR
        );
        assert_eq!(
            spawn(Weather::Fireflies, &mut rng, 100.0, 100.0, true).variant,
            VARIANT_FIREFLY
        );
    }
}
