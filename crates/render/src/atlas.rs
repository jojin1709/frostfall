//! Procedural texture atlas: snowflakes, petals, raindrop, splash and a solid
//! white cell for text.
//!
//! The app must work with zero external PNGs (AGENTS.md), so the atlas is
//! generated at startup. Layout is a 4x4 grid of 64x64 cells indexed by
//! `sim::Sprite::variant`:
//!
//! | 0 snow | 1 snow | 2 snow | 3 petal |
//! | 4 petal | 5 rain | 6 splash | 7 white |
//! | ... unused ...                    |

pub const CELL: u32 = 64;
pub const GRID: u32 = 4;
pub const SIZE: u32 = CELL * GRID;

/// Index of the solid white cell (debug text).
pub const WHITE_CELL: u32 = 7;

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
        // Snowflakes: (cell, radius factor, arm width).
        for (cell, radius, width) in [(0u32, 0.92f32, 2.2f32), (1, 0.85, 3.0), (2, 0.98, 1.6)] {
            draw_snowflake(&mut pixels, cell, radius, width, [255, 255, 255]);
        }
        draw_petal(&mut pixels, 3, [247, 182, 201]);
        draw_petal(&mut pixels, 4, [250, 205, 218]);
        draw_rain(&mut pixels, 5);
        draw_splash(&mut pixels, 6);
        fill_white(&mut pixels, WHITE_CELL);
        // Toy parts (snowman in app/toy.rs).
        draw_soft_circle(&mut pixels, 8, [255, 255, 255], 0.95);
        draw_soft_circle(&mut pixels, 9, [24, 24, 28], 0.5);
        draw_carrot(&mut pixels, 10);
        draw_rounded(&mut pixels, 11, [184, 32, 46]);
        // Phase 5 weather cells: 12 leaf, 13 star, 14 firefly, 15 spark.
        draw_petal(&mut pixels, 12, [230, 120, 42]);
        draw_rain(&mut pixels, 13);
        draw_soft_circle(&mut pixels, 14, [238, 255, 145], 0.25);
        draw_soft_circle(&mut pixels, 15, [255, 224, 150], 0.35);
        Self { pixels, size: SIZE }
    }

    /// UV rect of a cell with a half-texel inset.
    pub fn cell_uv(col: u32, row: u32) -> [f32; 4] {
        let cell = CELL as f32 / SIZE as f32;
        let x0 = col as f32 * cell + INSET;
        let y0 = row as f32 * cell + INSET;
        [x0, y0, x0 + cell - INSET * 2.0, y0 + cell - INSET * 2.0]
    }

    /// UV rect for a sprite variant (cell index = variant).
    pub fn sprite_uv(&self, variant: u32) -> [f32; 4] {
        let variant = variant % (GRID * GRID);
        Self::cell_uv(variant % GRID, variant / GRID)
    }

    pub fn white_uv(&self) -> [f32; 4] {
        self.sprite_uv(WHITE_CELL)
    }
}

impl Default for Atlas {
    fn default() -> Self {
        Self::new()
    }
}

fn put(pixels: &mut [u8], x: u32, y: u32, rgb: [u8; 3], alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let idx = ((y * SIZE + x) * 4) as usize;
    pixels[idx] = rgb[0];
    pixels[idx + 1] = rgb[1];
    pixels[idx + 2] = rgb[2];
    pixels[idx + 3] = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
}

/// Soft 6-fold symmetric snowflake with radial alpha falloff.
fn draw_snowflake(pixels: &mut [u8], cell: u32, radius: f32, arm_width: f32, rgb: [u8; 3]) {
    let (cx, cy) = (cell % GRID, cell / GRID);
    let center = CELL as f32 / 2.0;
    let r_max = (CELL as f32 / 2.0 - 2.0) * radius;
    let sector = std::f32::consts::PI / 3.0;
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
            alpha *= ((r_max - r) / 5.0).clamp(0.0, 1.0);
            if r < 3.5 {
                alpha = alpha.max(0.85);
            }
            put(pixels, cx * CELL + px, cy * CELL + py, rgb, alpha);
        }
    }
}

/// Soft elliptical petal.
fn draw_petal(pixels: &mut [u8], cell: u32, rgb: [u8; 3]) {
    let (cx, cy) = (cell % GRID, cell / GRID);
    let center = CELL as f32 / 2.0;
    let rx = CELL as f32 * 0.34;
    let ry = CELL as f32 * 0.22;
    for py in 0..CELL {
        for px in 0..CELL {
            let dx = (px as f32 + 0.5 - center) / rx;
            let dy = (py as f32 + 0.5 - center) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            let alpha = (1.15 - d).clamp(0.0, 1.0) * 0.95;
            put(pixels, cx * CELL + px, cy * CELL + py, rgb, alpha);
        }
    }
}

/// Thin vertical rain streak.
fn draw_rain(pixels: &mut [u8], cell: u32) {
    let (cx, cy) = (cell % GRID, cell / GRID);
    let center_x = CELL as f32 / 2.0;
    for py in 0..CELL {
        let v = py as f32 / CELL as f32;
        let vertical = (1.0 - (v - 0.5).abs() * 2.0).clamp(0.0, 1.0);
        for px in 0..CELL {
            let dx = (px as f32 + 0.5 - center_x).abs();
            let alpha = (1.0 - dx / 1.6).clamp(0.0, 1.0) * vertical;
            put(
                pixels,
                cx * CELL + px,
                cy * CELL + py,
                [200, 220, 255],
                alpha * 0.9,
            );
        }
    }
}

/// Small ring for a splash.
fn draw_splash(pixels: &mut [u8], cell: u32) {
    let (cx, cy) = (cell % GRID, cell / GRID);
    let center = CELL as f32 / 2.0;
    let ring = CELL as f32 * 0.28;
    for py in 0..CELL {
        for px in 0..CELL {
            let dx = px as f32 + 0.5 - center;
            let dy = py as f32 + 0.5 - center;
            let d = (dx * dx + dy * dy).sqrt();
            let alpha = (1.0 - (d - ring).abs() / 4.0).clamp(0.0, 1.0);
            put(
                pixels,
                cx * CELL + px,
                cy * CELL + py,
                [210, 230, 255],
                alpha * 0.8,
            );
        }
    }
}

fn fill_white(pixels: &mut [u8], cell: u32) {
    let (cx, cy) = (cell % GRID, cell / GRID);
    for py in 0..CELL {
        for px in 0..CELL {
            put(pixels, cx * CELL + px, cy * CELL + py, [255, 255, 255], 1.0);
        }
    }
}

/// Radial soft circle (toy body, glow).
fn draw_soft_circle(pixels: &mut [u8], cell: u32, rgb: [u8; 3], hardness: f32) {
    let (cx, cy) = (cell % GRID, cell / GRID);
    let center = CELL as f32 / 2.0;
    let radius = center - 1.0;
    for py in 0..CELL {
        for px in 0..CELL {
            let dx = px as f32 + 0.5 - center;
            let dy = py as f32 + 0.5 - center;
            let d = (dx * dx + dy * dy).sqrt() / radius;
            let edge = ((1.0 - d) / (1.0 - hardness).max(0.01)).clamp(0.0, 1.0);
            put(pixels, cx * CELL + px, cy * CELL + py, rgb, edge);
        }
    }
}

/// Downward carrot triangle.
fn draw_carrot(pixels: &mut [u8], cell: u32) {
    let (cx, cy) = (cell % GRID, cell / GRID);
    let height = CELL as f32 * 0.8;
    let top = (CELL as f32 - height) / 2.0;
    let half = CELL as f32 * 0.22;
    for py in 0..CELL {
        let t = ((py as f32 - top) / height).clamp(0.0, 1.0);
        let width = half * (1.0 - t);
        for px in 0..CELL {
            let dx = (px as f32 + 0.5 - CELL as f32 / 2.0).abs();
            let alpha = (1.0 - dx / width.max(0.5)).clamp(0.0, 1.0);
            put(
                pixels,
                cx * CELL + px,
                cy * CELL + py,
                [240, 140, 40],
                alpha,
            );
        }
    }
}

/// Rounded solid rectangle (hat).
fn draw_rounded(pixels: &mut [u8], cell: u32, rgb: [u8; 3]) {
    let (cx, cy) = (cell % GRID, cell / GRID);
    let margin = 6.0f32;
    let radius = 8.0f32;
    let lo = margin;
    let hi = CELL as f32 - margin;
    for py in 0..CELL {
        for px in 0..CELL {
            let x = px as f32 + 0.5;
            let y = py as f32 + 0.5;
            let dx = (lo + radius - x).max(0.0).max(x - (hi - radius));
            let dy = (lo + radius - y).max(0.0).max(y - (hi - radius));
            let d = (dx * dx + dy * dy).sqrt();
            let alpha = (1.0 - (d - radius).max(0.0)).clamp(0.0, 1.0);
            let inside = x >= lo && x <= hi && y >= lo && y <= hi;
            if inside {
                put(pixels, cx * CELL + px, cy * CELL + py, rgb, alpha);
            }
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
        assert_eq!(atlas.size, 256);
    }

    #[test]
    fn white_cell_is_opaque_white() {
        let atlas = Atlas::new();
        let cx = (WHITE_CELL % GRID) * CELL;
        let cy = (WHITE_CELL / GRID) * CELL;
        assert_eq!(pixel(&atlas, cx + 33, cy + 33), [255; 4]);
    }

    #[test]
    fn every_sprite_cell_has_visible_pixels() {
        let atlas = Atlas::new();
        for variant in 0..WHITE_CELL {
            let cx = (variant % GRID) * CELL;
            let cy = (variant / GRID) * CELL;
            let visible = (0..CELL)
                .flat_map(|y| (0..CELL).map(move |x| (x, y)))
                .filter(|&(x, y)| pixel(&atlas, cx + x, cy + y)[3] > 0)
                .count();
            assert!(
                visible > 50,
                "variant {variant} has only {visible} visible pixels"
            );
        }
    }

    #[test]
    fn sprite_cells_have_transparent_corners() {
        let atlas = Atlas::new();
        for variant in 0..WHITE_CELL {
            let cx = (variant % GRID) * CELL;
            let cy = (variant / GRID) * CELL;
            assert_eq!(
                pixel(&atlas, cx, cy)[3],
                0,
                "variant {variant} corner not transparent"
            );
            assert_eq!(pixel(&atlas, cx + CELL - 1, cy + CELL - 1)[3], 0);
        }
    }

    #[test]
    fn uv_rects_are_inside_the_texture_and_increasing() {
        for cell in 0..GRID * GRID {
            let uv = Atlas::cell_uv(cell % GRID, cell / GRID);
            assert!(uv[0] > 0.0 && uv[1] > 0.0 && uv[2] < 1.0 && uv[3] < 1.0);
            assert!(uv[2] > uv[0] && uv[3] > uv[1]);
        }
    }

    #[test]
    fn sprite_uv_maps_variants_to_distinct_cells() {
        let atlas = Atlas::new();
        let snow = atlas.sprite_uv(0);
        let petal = atlas.sprite_uv(3);
        let rain = atlas.sprite_uv(5);
        let splash = atlas.sprite_uv(6);
        let white = atlas.white_uv();
        assert_ne!(snow, petal);
        assert_ne!(petal, rain);
        assert_ne!(rain, splash);
        assert_ne!(splash, white);
        // Out-of-range variants wrap instead of panicking.
        assert_eq!(atlas.sprite_uv(16), atlas.sprite_uv(0));
    }
}
