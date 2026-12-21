//! Weather behaviors: snow, sakura petals and rain with splashes.
//!
//! Every behavior is a pure function over a particle, so the whole simulation
//! stays deterministic and unit-testable.

use crate::rng::Rng;

pub const VARIANT_SNOW: u32 = 0; // 0..=2
pub const VARIANT_PETAL: u32 = 3; // 3..=4
pub const VARIANT_RAIN: u32 = 5;
pub const VARIANT_SPLASH: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Snow,
    Sakura,
    Rain,
}

impl Weather {
    pub const ALL: [Weather; 3] = [Weather::Snow, Weather::Sakura, Weather::Rain];

    pub fn label(self) -> &'static str {
        match self {
            Weather::Snow => "Snow",
            Weather::Sakura => "Sakura",
            Weather::Rain => "Rain",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Weather::Snow => 0,
            Weather::Sakura => 1,
            Weather::Rain => 2,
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
}

/// A fresh falling particle for `weather`.
pub(crate) fn spawn(
    weather: Weather,
    rng: &mut Rng,
    width: f32,
    height: f32,
    anywhere: bool,
) -> Particle {
    let y = if anywhere {
        rng.range(0.0, height.max(1.0))
    } else {
        -rng.range(4.0, 40.0)
    };
    match weather {
        Weather::Snow => Particle {
            pos: [rng.range(0.0, width.max(1.0)), y],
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
            pos: [rng.range(0.0, width.max(1.0)), y],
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
            pos: [rng.range(0.0, width.max(1.0)), y],
            vy: rng.range(450.0, 900.0),
            drift: rng.range(-30.0, -5.0),
            phase: 0.0,
            size: rng.range(8.0, 14.0),
            alpha: rng.range(0.25, 0.5),
            variant: VARIANT_RAIN,
            life: f32::INFINITY,
            piled: false,
        },
    }
}

/// Advance one falling particle by one fixed step.
pub(crate) fn step(
    weather: Weather,
    p: &mut Particle,
    dt: f32,
    width: f32,
    height: f32,
) -> StepResult {
    match weather {
        Weather::Snow | Weather::Sakura => {
            let sway = if weather == Weather::Sakura {
                22.0
            } else {
                8.0
            };
            p.phase += dt * 1.5;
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

/// Advance a splash; returns true when it has expired.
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
            for _ in 0..200 {
                let p = spawn(weather, &mut rng, 800.0, 600.0, true);
                assert!((0.0..=800.0).contains(&p.pos[0]));
                assert!((0.0..=600.0).contains(&p.pos[1]));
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
            step(Weather::Snow, &mut p, 1.0 / 30.0, 800.0, 600.0),
            StepResult::Respawn
        ));
    }

    #[test]
    fn rain_reports_a_splash_at_the_ground() {
        let mut rng = rng();
        let mut p = spawn(Weather::Rain, &mut rng, 800.0, 600.0, true);
        p.pos[1] = 599.0;
        assert!(matches!(
            step(Weather::Rain, &mut p, 1.0 / 30.0, 800.0, 600.0),
            StepResult::Splash
        ));
    }

    #[test]
    fn splash_expires_after_its_lifetime() {
        let mut rng = rng();
        let mut s = spawn_splash(&mut rng, 400.0, 600.0);
        let mut steps = 0;
        while !step_splash(&mut s, 1.0 / 30.0) {
            steps += 1;
            assert!(steps < 100, "splash never expired");
        }
        assert!(s.life <= 0.0);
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
    }
}
