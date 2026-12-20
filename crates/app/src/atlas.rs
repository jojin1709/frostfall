//! Procedural texture atlas: three snowflake variants plus one solid white cell.
//!
//! The app must work with zero external PNGs (AGENTS.md), so the atlas is
//! generated at startup. Layout is a 2x2 grid of 64x64 cells:
//!
//! | (0,0) | (1,0) |
//! | (0,1) | white |
//!
//! The white cell is reused by the debug text renderer.

pub const CELL: u32 = 64;
pub const GRID: u32 = 2;
pub const SIZE: u32 = CELL * GRID;

/// Half-texel inset so linear filtering never bleeds between cells.
const INSET: f32 = 0.5 / SIZE as f32;

#[derive(Clone, Debug)]
pub struct Atlas {
    pub pixels: Vec<u8>,
    pub size: u32,
}

impl Atlas {
    pub fn new() -> Self {
        let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
        // (cell_x, cell_y, radius factor, arm width factor, seed)
        let variants = [
            (0, 0, 0.92f32, 2.2f32),
            (1, 0, 0.85, 3.0),
            (0, 1, 0.98, 1.6),
        ];
        for (cx, cy, radius, width) in variants {
            draw_snowflake(&mut pixels, cx, cy, radius, width);
        }
        fill_white(&mut pixels, 1, 1);
        Self { pixels, size: SIZE }
    }

    /// UV rect of a cell with a half-texel inset.
    pub fn cell_uv(col: u32, row: u32) -> [f32; 4] {
        let cell = CELL as f32 / SIZE as f32;
        let x0 = col as f32 * cell + INSET;
        let y0 = row as f32 * cell + INSET;
        [x0, y0, x0 + cell - INSET * 2.0, y0 + cell - INSET * 2.0]
    }

    pub fn snow_uv(&self, variant: u32) -> [f32; 4] {
        match variant % 3 {
            0 => Self::cell_uv(0, 0),
            1 => Self::cell_uv(1, 0),
            _ => Self::cell_uv(0, 1),
        }
    }

    pub fn white_uv(&self) -> [f32; 4] {
        Self::cell_uv(1, 1)
    }
}

impl Default for Atlas {
    fn default() -> Self {
        Self::new()
    }
}

/// Soft 6-fold symmetric snowflake, white with radial alpha falloff.
fn draw_snowflake(pixels: &mut [u8], cell_x: u32, cell_y: u32, radius: f32, arm_width: f32) {
    let center = CELL as f32 / 2.0;
    let r_max = (CELL as f32 / 2.0 - 2.0) * radius;
    let sector = std::f32::consts::PI / 3.0; // 60 degrees

    for py in 0..CELL {
        for px in 0..CELL {
            let dx = px as f32 + 0.5 - center;
            let dy = py as f32 + 0.5 - center;
            let r = (dx * dx + dy * dy).sqrt();
            if r > r_max {
                continue;
            }
            let angle = dy.atan2(dx);
            let folded = (angle.rem_euclid(sector) - sector / 2.0).abs();
            let dist_from_arm = r * folded.sin();
            let width = arm_width * (1.0 - 0.55 * r / r_max);
            let mut alpha = (1.0 - dist_from_arm / width).clamp(0.0, 1.0);
            // Soft radial edge + a brighter core.
            alpha *= ((r_max - r) / 5.0).clamp(0.0, 1.0);
            if r < 3.5 {
                alpha = alpha.max(0.85);
            }
            if alpha <= 0.0 {
                continue;
            }
            let idx = ((cell_y * CELL + py) * SIZE + cell_x * CELL + px) as usize * 4;
            pixels[idx] = 255;
            pixels[idx + 1] = 255;
            pixels[idx + 2] = 255;
            pixels[idx + 3] = (alpha * 255.0) as u8;
        }
    }
}

fn fill_white(pixels: &mut [u8], cell_x: u32, cell_y: u32) {
    for py in 0..CELL {
        for px in 0..CELL {
            let idx = ((cell_y * CELL + py) * SIZE + cell_x * CELL + px) as usize * 4;
            pixels[idx..idx + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(atlas: &Atlas, x: u32, y: u32) -> [u8; 4] {
        let idx = ((y * SIZE + x) * 4) as usize;
        [
            atlas.pixels[idx],
            atlas.pixels[idx + 1],
            atlas.pixels[idx + 2],
            atlas.pixels[idx + 3],
        ]
    }

    #[test]
    fn has_expected_buffer_size() {
        let atlas = Atlas::new();
        assert_eq!(atlas.pixels.len(), (SIZE * SIZE * 4) as usize);
        assert_eq!(atlas.size, 128);
    }

    #[test]
    fn white_cell_is_opaque_white() {
        let atlas = Atlas::new();
        assert_eq!(pixel(&atlas, CELL + CELL / 2, CELL + CELL / 2), [255; 4]);
        assert_eq!(pixel(&atlas, CELL + 1, CELL + 1), [255; 4]);
    }

    #[test]
    fn snowflake_cells_have_alpha_and_transparent_corners() {
        let atlas = Atlas::new();
        for (cx, cy) in [(0u32, 0u32), (1, 0), (0, 1)] {
            // Center has visible alpha.
            assert!(pixel(&atlas, cx * CELL + CELL / 2, cy * CELL + CELL / 2)[3] > 0);
            // Cell corner stays fully transparent.
            assert_eq!(pixel(&atlas, cx * CELL, cy * CELL)[3], 0);
        }
    }

    #[test]
    fn uv_rects_are_inside_the_texture_and_increasing() {
        for (col, row) in [(0u32, 0u32), (1, 0), (0, 1), (1, 1)] {
            let uv = Atlas::cell_uv(col, row);
            assert!(uv[0] > 0.0 && uv[1] > 0.0 && uv[2] < 1.0 && uv[3] < 1.0);
            assert!(uv[2] > uv[0] && uv[3] > uv[1]);
            assert!(uv[0] < 1.0 && uv[1] < 1.0);
        }
    }

    #[test]
    fn snow_uv_wraps_variant_index() {
        let atlas = Atlas::new();
        assert_eq!(atlas.snow_uv(0), atlas.snow_uv(3));
        assert_ne!(atlas.snow_uv(0), atlas.snow_uv(1));
        assert_ne!(atlas.snow_uv(1), atlas.snow_uv(2));
    }
}
