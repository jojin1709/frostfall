//! Render-independent particle description produced by the simulation.

/// Atlas variant of the solid white cell (piles, debug lines, text).
pub const SOLID_VARIANT: u32 = 7;

/// One textured quad the renderer should draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// Top-left position in physical pixels.
    pub pos: [f32; 2],
    /// Width and height in physical pixels.
    pub size: [f32; 2],
    pub alpha: f32,
    /// Atlas variant understood by the render crate:
    /// 0-2 snowflakes, 3-4 petals, 5 raindrop, 6 splash, 7 solid white.
    pub variant: u32,
}
