//! Render-independent particle description produced by the simulation.

/// One textured quad the renderer should draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// Top-left position in physical pixels.
    pub pos: [f32; 2],
    /// Edge length in physical pixels.
    pub size: f32,
    pub alpha: f32,
    /// Atlas variant understood by the render crate:
    /// 0-2 snowflakes, 3-4 petals, 5 raindrop, 6 splash.
    pub variant: u32,
}
