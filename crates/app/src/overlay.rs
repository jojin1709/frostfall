//! One borderless, transparent, always-on-top, click-through overlay window
//! per monitor (AGENTS.md hard rule 3) plus its surface, scene and per-window
//! render state.

use std::sync::Arc;
use std::time::Instant;

use platform::OverlayHost;
use render::{wgpu, Gpu, QuadRenderer};
use sim::{FixedTimestep, Intensity, Scene, Sprite, Weather, WindowInfo};

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowLevel};

use crate::debug_draw;
use crate::debug_text;
use crate::settings::Settings;

/// Base seed for the per-window deterministic simulations.
pub const BASE_SEED: u32 = 0x00C0_FFEE;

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

pub struct OverlayWindow {
    pub window: Arc<Window>,
    pub rect: OverlayRect,
    pub fps: f32,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: QuadRenderer,
    atlas: render::Atlas,
    scene: Scene,
    timestep: FixedTimestep,
    sprites: Vec<Sprite>,
    last_frame: Instant,
    frames: u32,
    fps_started: Instant,
}

impl OverlayWindow {
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: &Gpu,
        host: &dyn OverlayHost,
        rect: OverlayRect,
        settings: &Settings,
    ) -> anyhow::Result<Self> {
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
        let attrs = host.configure_window_attributes(attrs);
        let window = Arc::new(event_loop.create_window(attrs)?);

        // Windows shrinks/moves a window when it lands on a monitor with a
        // different DPI (WM_DPICHANGED preserves the *logical* size), so a
        // window created on the primary monitor can end up at 80% of a
        // 100%-DPI monitor. Position first, then force the exact physical
        // size of the target monitor. Resized events re-apply it.
        window.set_outer_position(PhysicalPosition::new(rect.x, rect.y));
        let desired = PhysicalSize::new(rect.width.max(1), rect.height.max(1));
        if window.inner_size() != desired {
            let _ = window.request_inner_size(desired);
        }
        let size = window.inner_size().max(PhysicalSize::new(1, 1));

        let surface = gpu.instance.create_surface(window.clone())?;
        let caps = surface.get_capabilities(&gpu.adapter);
        if !caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
        {
            anyhow::bail!(
                "surface does not support PreMultiplied alpha (supported: {:?}) - \
                 the transparency gate fails; record it in docs/blockers.md",
                caps.alpha_modes
            );
        }
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width, size.height)
            .ok_or_else(|| anyhow::anyhow!("surface is not supported by the chosen adapter"))?;
        config.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        if caps.formats.contains(&wgpu::TextureFormat::Bgra8Unorm) {
            config.format = wgpu::TextureFormat::Bgra8Unorm;
        }
        surface.configure(&gpu.device, &config);

        let atlas = render::Atlas::new();
        let renderer = QuadRenderer::new(&gpu.device, &gpu.queue, config.format, &atlas);

        let seed = BASE_SEED ^ rect.x as u32 ^ ((rect.y as u32) << 8) ^ (rect.width << 16);
        let mut scene = Scene::new(config.width as f32, config.height as f32, seed);
        for weather in Weather::ALL {
            scene.set_enabled(weather, settings.effects.enabled(weather));
        }
        scene.set_intensity(settings.intensity.into());
        scene.set_reduce_motion(platform::reduce_motion());
        scene.set_lightning(settings.lightning);

        tracing::info!(
            name = %rect.name,
            x = rect.x,
            y = rect.y,
            width = rect.width,
            height = rect.height,
            window_width = size.width,
            window_height = size.height,
            scale_factor = rect.scale_factor,
            format = ?config.format,
            "overlay window created"
        );

        window.set_visible(true);
        // Apply the permanent click-through styles AFTER the window is shown:
        // winit rewrites GWL_EXSTYLE from its own flags on every style update.
        host.prepare_overlay_window(&window);

        Ok(Self {
            window,
            rect,
            fps: 0.0,
            surface,
            config,
            renderer,
            atlas,
            scene,
            timestep: FixedTimestep::new(settings.fps_cap.max(1) as f32, 4),
            sprites: Vec::with_capacity(4096),
            last_frame: Instant::now(),
            frames: 0,
            fps_started: Instant::now(),
        })
    }

    pub fn set_effect(&mut self, weather: Weather, enabled: bool) {
        self.scene.set_enabled(weather, enabled);
    }

    pub fn set_intensity(&mut self, intensity: Intensity) {
        self.scene.set_intensity(intensity);
    }

    pub fn set_fps_cap(&mut self, fps_cap: u32) {
        self.timestep = FixedTimestep::new(fps_cap.max(1) as f32, 4);
    }

    pub fn set_lightning(&mut self, enabled: bool) {
        self.scene.set_lightning(enabled);
    }

    pub fn set_cursor(&mut self, global_cursor: Option<(i32, i32)>) {
        let local = global_cursor.and_then(|(gx, gy)| {
            let lx = gx - self.rect.x;
            let ly = gy - self.rect.y;
            if lx >= 0 && ly >= 0 && lx < self.rect.width as i32 && ly < self.rect.height as i32 {
                Some([lx as f32, ly as f32])
            } else {
                None
            }
        });
        self.scene.set_cursor(local);
    }

    pub fn particle_count(&self) -> usize {
        self.scene.particle_count()
    }

    /// Replace the window snapshot used for snow piling.
    /// Converts global virtual-desktop coordinates into this overlay's local
    /// coordinate space so multi-monitor and negative-origin setups align.
    pub fn set_windows(&mut self, windows: &[WindowInfo]) {
        let local: Vec<WindowInfo> = windows
            .iter()
            .filter_map(|w| translate_to_overlay(&self.rect, w))
            .collect();
        self.scene.set_windows(&local);
    }

    pub fn resize(&mut self, gpu: &Gpu, host: &dyn OverlayHost, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&gpu.device, &self.config);
        self.scene.resize(size.width as f32, size.height as f32);
        // DPI changes make winit rewrite the window styles; re-apply ours.
        host.prepare_overlay_window(&self.window);
    }

    /// Advance the simulation and draw one frame.
    pub fn render(&mut self, gpu: &Gpu, debug: bool) -> anyhow::Result<()> {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.25);
        self.last_frame = now;

        for _ in 0..self.timestep.advance(dt) {
            self.scene.update(self.timestep.step);
        }

        self.sprites.clear();
        self.scene.write_sprites(&mut self.sprites);
        if debug {
            let text = format!(
                "FPS {} P {} {}X{}",
                self.fps.round() as u32,
                self.particle_count(),
                self.config.width,
                self.config.height
            );
            debug_text::text_sprites(&text, [8.0, 8.0], 2.0, &mut self.sprites);
            debug_draw::windows(&self.scene, &mut self.sprites);
        }

        self.renderer
            .present(gpu, &self.surface, &self.config, &self.atlas, &self.sprites)?;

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

/// Translate a window from virtual-desktop coordinates into an overlay's local
/// coordinates. Returns `None` if the window does not intersect the overlay.
pub fn translate_to_overlay(overlay: &OverlayRect, window: &WindowInfo) -> Option<WindowInfo> {
    let ow = overlay.width as i32;
    let oh = overlay.height as i32;
    let lx = window.rect.x.saturating_sub(overlay.x);
    let ly = window.rect.y.saturating_sub(overlay.y);
    let right = lx.saturating_add(window.rect.width as i32);
    let bottom = ly.saturating_add(window.rect.height as i32);
    if right <= 0 || bottom <= 0 || lx >= ow || ly >= oh {
        return None;
    }
    Some(WindowInfo {
        id: window.id,
        rect: sim::RectI::new(lx, ly, window.rect.width, window.rect.height),
    })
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
        let left = rect(-2560, -300, 2560, 1440, 1.25);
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

    #[test]
    fn translate_to_overlay_shifts_and_culls_windows() {
        let right = rect(1920, 0, 1920, 1080, 1.0);
        let on_left = WindowInfo {
            id: 1,
            rect: sim::RectI::new(100, 200, 400, 300),
        };
        assert_eq!(translate_to_overlay(&right, &on_left), None);

        let on_right = WindowInfo {
            id: 2,
            rect: sim::RectI::new(2020, 150, 500, 300),
        };
        let shifted = translate_to_overlay(&right, &on_right).unwrap();
        assert_eq!(shifted.rect.x, 100);
        assert_eq!(shifted.rect.y, 150);

        let negative = rect(-1920, -200, 1920, 1080, 1.25);
        let on_neg = WindowInfo {
            id: 3,
            rect: sim::RectI::new(-1800, -100, 300, 200),
        };
        let shifted_neg = translate_to_overlay(&negative, &on_neg).unwrap();
        assert_eq!(shifted_neg.rect.x, 120);
        assert_eq!(shifted_neg.rect.y, 100);
    }
}
