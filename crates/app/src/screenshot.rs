//! `--screenshot-test`: render one frame offscreen (no window), assert the
//! premultiplied-alpha invariants on the readback and write `screenshot.png`.
//!
//! This is the headless half of the transparency gate: it proves the renderer
//! produces a transparent background with visible, correctly premultiplied
//! particles. Actual DWM compositing is verified by the desktop-capture check
//! documented in docs/MANUAL_TEST.md.

use crate::atlas::Atlas;
use crate::debug_text;
use crate::particles::{FixedTimestep, ParticleField};
use crate::renderer::{Gpu, SnowRenderer};

pub const WIDTH: u32 = 800;
pub const HEIGHT: u32 = 600;
pub const PARTICLE_COUNT: usize = 400;
const OUTPUT_PATH: &str = "screenshot.png";

pub fn run() -> anyhow::Result<()> {
    let gpu = Gpu::new()?;
    let atlas = Atlas::new();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let renderer = SnowRenderer::new(&gpu.device, &gpu.queue, format, &atlas);

    let mut field = ParticleField::new(PARTICLE_COUNT, WIDTH as f32, HEIGHT as f32, 0xDECA_F000);
    let mut timestep = FixedTimestep::new(30.0, 4);
    for _ in 0..30 {
        for _ in 0..timestep.advance(1.0 / 30.0) {
            field.update(timestep.step);
        }
    }

    let mut instances = Vec::new();
    field.write_instances(&atlas, &mut instances);
    debug_text::text_instances("FPS 30 P 400", [8.0, 8.0], 2.0, &atlas, &mut instances);

    renderer.write_globals(&gpu.queue, WIDTH as f32, HEIGHT as f32);
    renderer.upload_instances(&gpu.queue, &instances);

    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screenshot.color"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    let bytes_per_row = WIDTH * 4;
    let padded_bytes_per_row = bytes_per_row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("screenshot.readback"),
        size: (padded_bytes_per_row * HEIGHT) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("screenshot.encoder"),
        });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("screenshot.pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        renderer.draw(&mut pass, instances.len() as u32);
    }
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(HEIGHT),
            },
        },
        wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit(Some(encoder.finish()));

    let slice = readback.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|err| anyhow::anyhow!("device poll failed: {err:?}"))?;
    rx.recv()??;

    let data = slice.get_mapped_range()?;
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for row in 0..HEIGHT {
        let start = (row * padded_bytes_per_row) as usize;
        pixels.extend_from_slice(&data[start..start + bytes_per_row as usize]);
    }
    drop(data);
    readback.unmap();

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
        "expected visible snow pixels, found {visible}"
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
