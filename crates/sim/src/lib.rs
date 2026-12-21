//! Frostfall simulation core: pure physics, no OS or GPU dependencies.
//!
//! Deterministic by construction: seeded RNG and a fixed timestep. The render
//! crate only consumes [`Sprite`]s, so this crate stays testable on any host.

#![forbid(unsafe_code)]

mod geom;
mod heightmap;
mod rng;
mod sprite;
mod system;
mod timestep;
mod weather;

pub use geom::RectI;
pub use rng::Rng;
pub use sprite::{Sprite, SOLID_VARIANT};
pub use system::{Intensity, Scene, WindowInfo};
pub use timestep::FixedTimestep;
pub use weather::Weather;
