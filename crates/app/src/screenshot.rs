//! `--screenshot-test`: render one frame offscreen (no window), assert the
//! premultiplied-alpha invariants on the readback and write `screenshot.png`.
//!
//! This is the headless half of the transparency verification: it proves the
//! renderer produces a transparent background with visible, correctly
//! premultiplied particles. Actual DWM compositing is covered by
//! scripts/verify-overlay.ps1 and docs/MANUAL_TEST.md.

use render::{Atlas, Gpu};
use sim::{FixedTimestep, Intensity, Scene, Weather};

use crate::debug_text;

pub const WIDTH: u32 = 1920;
pub const HEIGHT: u32 = 1080;
const OUTPUT_PATH: &str = "screenshot.png";

pub fn run() -> anyhow::Result<()> {
    let gpu = Gpu::new()?;
    let atlas = Atlas::new();

    let mut scene = Scene::new(WIDTH as f32, HEIGHT as f32, 0xDECA_F000);
    for weather in Weather::ALL {
        scene.set_enabled(weather, true);
    }
    scene.set_intensity(Intensity::Medium);

    let mut timestep = FixedTimestep::new(30.0, 4);
    for _ in 0..90 {
        for _ in 0..timestep.advance(1.0 / 30.0) {
            scene.update(timestep.step);
        }
    }

    let mut sprites = Vec::new();
    scene.write_sprites(&mut sprites);
    debug_text::text_sprites(
        &format!("FPS 30 P {}", sprites.len()),
        [8.0, 8.0],
        2.0,
        &mut sprites,
    );

    let pixels = render::render_sprites_to_rgba(&gpu, &atlas, &sprites, WIDTH, HEIGHT)?;

    // Transparency assertions on the rendered frame.
    let total = (WIDTH * HEIGHT) as usize;
    let mut transparent = 0usize;
    let mut visible = 0usize;
    for px in pixels.as_chunks::<4>().0 {
        if px[3] == 0 {
            transparent += 1;
        } else {
            visible += 1;
            // Premultiplied invariant: every channel <= alpha (+ filter slack).
            for &channel in &px[..3] {
                anyhow::ensure!(
                    channel as u32 <= px[3] as u32 + 2,
                    "pixel is not premultiplied: rgb {:?} alpha {}",
                    &px[..3],
                    px[3]
                );
            }
        }
    }
    anyhow::ensure!(
        transparent * 100 / total >= 90,
        "background is not transparent enough: {transparent}/{total} fully transparent pixels"
    );
    anyhow::ensure!(
        visible > 100,
        "expected visible particle pixels, found {visible}"
    );

    let file = std::fs::File::create(OUTPUT_PATH)?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&pixels)?;

    println!(
        "screenshot-test: wrote {OUTPUT_PATH} ({WIDTH}x{HEIGHT}, {visible} visible px, {transparent} transparent px)"
    );
    Ok(())
}
