//! Frostfall renderer: wgpu instanced textured quads from one procedural
//! atlas, with premultiplied alpha.
//!
//! Hard rules honored here (AGENTS.md #5): ONLY dx12 (Windows) and metal
//! (macOS) backends, `PreMultiplied` alpha, low-power adapter, instanced quads
//! + one texture atlas. This crate only consumes [`sim::Sprite`] values.

mod atlas;
mod gpu;
mod offscreen;
mod pipeline;

pub use atlas::{Atlas, WHITE_CELL};
pub use gpu::{backends, Gpu};
pub use offscreen::render_sprites_to_rgba;
pub use pipeline::QuadRenderer;
pub use wgpu;
