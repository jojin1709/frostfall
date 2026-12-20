//! Frostfall simulation core: pure physics, no OS or GPU dependencies.
//!
//! Deterministic by construction: seeded RNG and a fixed timestep. The render
//! crate only consumes [`Sprite`]s, so this crate stays testable on any host.

#![forbid(unsafe_code)]

mod rng;
mod sprite;
mod system;
mod timestep;
mod weather;

pub use rng::Rng;
pub use sprite::Sprite;
pub use system::{Intensity, Scene};
pub use timestep::FixedTimestep;
pub use weather::Weather;
