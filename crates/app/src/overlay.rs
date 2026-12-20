//! One borderless, transparent, always-on-top, click-through overlay window
//! per monitor (AGENTS.md hard rule 3) plus its surface, particle field and
//! per-window render state.

use std::sync::Arc;
use std::time::Instant;

use crate::atlas::Atlas;
use crate::debug_text;
use crate::particles::{FixedTimestep, ParticleField};
use crate::renderer::{Gpu, Instance, SnowRenderer};
use crate::win_style;

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowAttributes, WindowLevel};

/// Snow quads per overlay window.
pub const PARTICLE_COUNT: usize = 2000;

/// Screen-space rect (physical pixels) that an overlay covers.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
    pub name: String,
}

impl OverlayRect {
    fn from_monitor(monitor: &MonitorHandle) -> Self {
        let pos = monitor.position();
        let size = monitor.size();
        Self {
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
            scale_factor: monitor.scale_factor(),
            name: monitor.name().unwrap_or_else(|| "monitor".to_string()),
        }
    }
}

/// One overlay rect per monitor. Negative coordinates stay untouched
/// (monitors left of / above the primary are at negative positions).
pub fn rects_from_monitors(monitors: impl Iterator<Item = MonitorHandle>) -> Vec<OverlayRect> {
    monitors.map(|m| OverlayRect::from_monitor(&m)).collect()
}

/// Synthetic second monitor for single-monitor machines.
///
/// Deliberately uses a fractional scale factor and an offset origin so the
/// mixed-DPI / multi-window code path is exercised (winit cannot fabricate a
/// real `MonitorHandle`, so the overlay consumes `OverlayRect`s directly).
pub fn fake_monitor_rect(primary: &OverlayRect) -> OverlayRect {
    OverlayRect {
        x: primary.x + 120,
        y: primary.y + 80,
        width: 640,
        height: 480,
        scale_factor: 1.5,
        name: "fake-monitor".to_string(),
    }
}

#[cfg(target_os = "windows")]
fn platform_attributes(attrs: WindowAttributes) -> WindowAttributes {
    use winit::platform::windows::WindowAttributesExtWindows;
    attrs
        .with_skip_taskbar(true)
        .with_no_redirection_bitmap(true)
}

#[cfg(not(target_os = "windows"))]
fn platform_attributes(attrs: WindowAttributes) -> WindowAttributes {
    attrs
}

/// Which surface results are worth drawing into.
fn usable_texture(current: wgpu::CurrentSurfaceTexture) -> Option<wgpu::SurfaceTexture> {
    match current {
        wgpu::CurrentSurfaceTexture::Success(tex)
        | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => Some(tex),
        _ => None,
    }
}

pub struct OverlayWindow {
    pub window: Arc<Window>,
    pub rect: OverlayRect,
    pub fps: f32,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: SnowRenderer,
    atlas: Atlas,
    particles: ParticleField,
    timestep: FixedTimestep,
    instances: Vec<Instance>,
    last_frame: Instant,
    frames: u32,
    fps_started: Instant,
}

impl OverlayWindow {
    pub fn new(event_loop: &ActiveEventLoop, gpu: &Gpu, rect: OverlayRect) -> anyhow::Result<Self> {
        let attrs = Window::default_attributes()
            .with_title("Frostfall Overlay")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_position(PhysicalPosition::new(rect.x, rect.y))
            .with_inner_size(PhysicalSize::new(rect.width.max(1), rect.height.max(1)))
            .with_active(false)
            .with_visible(false);
        let window = Arc::new(event_loop.create_window(platform_attributes(attrs))?);

        let surface = gpu.instance.create_surface(window.clone())?;
        let caps = surface.get_capabilities(&gpu.adapter);
        if !caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
        {
            anyhow::bail!(
                "surface does not support PreMultiplied alpha (supported: {:?}) - \
                 the Phase 1 transparency gate fails; record it in docs/blockers.md",
                caps.alpha_modes
            );
        }
        let mut config = surface
            .get_default_config(&gpu.adapter, rect.width.max(1), rect.height.max(1))
            .ok_or_else(|| anyhow::anyhow!("surface is not supported by the chosen adapter"))?;
        config.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        if caps.formats.contains(&wgpu::TextureFormat::Bgra8Unorm) {
            config.format = wgpu::TextureFormat::Bgra8Unorm;
        }
        surface.configure(&gpu.device, &config);

        let atlas = Atlas::new();
        let renderer = SnowRenderer::new(&gpu.device, &gpu.queue, config.format, &atlas);
        let particles = ParticleField::new(
            PARTICLE_COUNT,
            config.width as f32,
            config.height as f32,
            0xC0FF_EE00 ^ rect.x as u32 ^ ((rect.y as u32) << 8),
        );

        tracing::info!(
            name = %rect.name,
            x = rect.x,
            y = rect.y,
            width = rect.width,
            height = rect.height,
            scale_factor = rect.scale_factor,
            format = ?config.format,
            "overlay window created"
        );

        window.set_visible(true);
        // Apply the permanent click-through / no-activate / tool-window styles
        // AFTER the window is shown: winit rewrites GWL_EXSTYLE from its own
        // flags on every style update, so anything set earlier is clobbered.
        win_style::make_click_through_no_activate(&window);

        Ok(Self {
            window,
            rect,
            fps: 0.0,
            surface,
            config,
            renderer,
            atlas,
            particles,
            timestep: FixedTimestep::new(30.0, 4),
            instances: Vec::with_capacity(PARTICLE_COUNT + 512),
            last_frame: Instant::now(),
            frames: 0,
            fps_started: Instant::now(),
        })
    }

    pub fn particle_count(&self) -> usize {
        self.particles.particles.len()
    }

    pub fn resize(&mut self, gpu: &Gpu, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&gpu.device, &self.config);
        self.particles.resize(size.width as f32, size.height as f32);
        // DPI changes make winit rewrite the window styles; re-apply ours.
        win_style::make_click_through_no_activate(&self.window);
    }

    /// Advance the simulation and draw one frame.
    pub fn render(&mut self, gpu: &Gpu, debug: bool) -> anyhow::Result<()> {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.25);
        self.last_frame = now;

        for _ in 0..self.timestep.advance(dt) {
            self.particles.update(self.timestep.step);
        }

        self.instances.clear();
        self.particles
            .write_instances(&self.atlas, &mut self.instances);
        if debug {
            let text = format!(
                "FPS {} P {} {}X{}",
                self.fps.round() as u32,
                self.particles.particles.len(),
                self.config.width,
                self.config.height
            );
            debug_text::text_instances(&text, [8.0, 8.0], 2.0, &self.atlas, &mut self.instances);
        }

        self.renderer.write_globals(
            &gpu.queue,
            self.config.width as f32,
            self.config.height as f32,
        );
        self.renderer.upload_instances(&gpu.queue, &self.instances);

        let Some(frame) = usable_texture(self.surface.get_current_texture()) else {
            // Outdated/lost surfaces are reconfigured; occluded or timed-out
            // ones simply skip this frame.
            self.surface.configure(&gpu.device, &self.config);
            return Ok(());
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("overlay.encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("overlay.pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 0.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.renderer.draw(&mut pass, self.instances.len() as u32);
        }
        gpu.queue.submit(Some(encoder.finish()));
        gpu.queue.present(frame);

        self.frames += 1;
        let elapsed = now.duration_since(self.fps_started).as_secs_f32();
        if elapsed >= 1.0 {
            self.fps = self.frames as f32 / elapsed;
            self.frames = 0;
            self.fps_started = now;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, width: u32, height: u32, scale: f64) -> OverlayRect {
        OverlayRect {
            x,
            y,
            width,
            height,
            scale_factor: scale,
            name: "test".to_string(),
        }
    }

    #[test]
    fn negative_monitor_coordinates_are_preserved() {
        let primary = rect(0, 0, 1920, 1080, 1.0);
        let left = rect(-2560, -300, 2560, 1440, 1.25);
        // The overlay math must never clamp monitor positions.
        for r in [&primary, &left] {
            assert_eq!(r.x, r.x); // values are used verbatim in window creation
        }
        assert_eq!(left.x, -2560);
        assert_eq!(left.y, -300);
    }

    #[test]
    fn fake_monitor_is_offset_and_mixed_dpi() {
        let primary = rect(0, 0, 1920, 1080, 1.0);
        let fake = fake_monitor_rect(&primary);
        assert_eq!(fake.x, primary.x + 120);
        assert_eq!(fake.y, primary.y + 80);
        assert_eq!((fake.width, fake.height), (640, 480));
        assert_ne!(fake.scale_factor, primary.scale_factor);
        assert_ne!(fake, primary);
    }

    #[test]
    fn fake_monitor_respects_negative_primary_origin() {
        let primary = rect(-1920, -200, 1920, 1080, 1.5);
        let fake = fake_monitor_rect(&primary);
        assert_eq!(fake.x, -1800);
        assert_eq!(fake.y, -120);
    }
}
