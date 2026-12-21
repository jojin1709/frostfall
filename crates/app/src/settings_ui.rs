//! On-demand native Settings / Control Panel window.
//!
//! Uses the existing `wgpu` + `QuadRenderer` + bitmap text pipeline (zero
//! extra dependencies, keeps `app.exe` under 3 MB). Spawned on demand and
//! fully destroyed when closed (AGENTS.md hard rule 7).

use std::sync::Arc;

use render::{wgpu, Atlas, Gpu, QuadRenderer};
use sim::{Intensity, Sprite, Weather, SOLID_VARIANT};
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

use crate::app::TrayAction;
use crate::debug_text;
use crate::settings::Settings;
use crate::toy::ToyKind;

pub const PANEL_W: u32 = 420;
pub const PANEL_H: u32 = 460;

// Atlas cells used for accents.
const CELL_HAT: u32 = 11; // red accent
const CELL_DOT: u32 = 9; // dark charcoal card/button bg
const CELL_FIREFLY: u32 = 14; // warm active indicator

struct ButtonDef {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &'static str,
    action: TrayAction,
    active: bool,
}

pub struct SettingsWindow {
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: QuadRenderer,
    atlas: Atlas,
    cursor: (f32, f32),
    dirty: bool,
}

impl SettingsWindow {
    pub fn new(event_loop: &ActiveEventLoop, gpu: &Gpu) -> anyhow::Result<Self> {
        let attrs = Window::default_attributes()
            .with_title("Frostfall - Settings")
            .with_inner_size(PhysicalSize::new(PANEL_W, PANEL_H))
            .with_resizable(false)
            .with_visible(true);
        let window = Arc::new(event_loop.create_window(attrs)?);
        let surface = gpu.instance.create_surface(window.clone())?;
        let mut config = surface
            .get_default_config(&gpu.adapter, PANEL_W, PANEL_H)
            .ok_or_else(|| anyhow::anyhow!("settings surface not supported"))?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&gpu.device, &config);

        let atlas = Atlas::new();
        let renderer = QuadRenderer::new(&gpu.device, &gpu.queue, config.format, &atlas);
        window.request_redraw();

        Ok(Self {
            window,
            surface,
            config,
            renderer,
            atlas,
            cursor: (0.0, 0.0),
            dirty: true,
        })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.window.request_redraw();
    }

    /// Returns `(close_requested, optional_action)`.
    pub fn on_event(
        &mut self,
        event: &WindowEvent,
        settings: &Settings,
        paused: bool,
    ) -> (bool, Option<TrayAction>) {
        match event {
            WindowEvent::CloseRequested => (true, None),
            WindowEvent::RedrawRequested => {
                self.dirty = true;
                (false, None)
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x as f32, position.y as f32);
                (false, None)
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let (cx, cy) = self.cursor;
                let action = layout_buttons(settings, paused)
                    .into_iter()
                    .find(|b| cx >= b.x && cx <= b.x + b.w && cy >= b.y && cy <= b.y + b.h)
                    .map(|b| b.action);
                if action.is_some() {
                    self.dirty = true;
                    self.window.request_redraw();
                }
                (false, action)
            }
            _ => (false, None),
        }
    }

    pub fn render(&mut self, gpu: &Gpu, settings: &Settings, paused: bool) -> anyhow::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        self.dirty = false;
        let sprites = build_sprites(settings, paused);
        self.renderer
            .present(gpu, &self.surface, &self.config, &self.atlas, &sprites)
    }
}

fn layout_buttons(settings: &Settings, paused: bool) -> Vec<ButtonDef> {
    let intensity: Intensity = settings.intensity.into();
    let e = settings.effects;
    vec![
        // Row 1-3: Effects
        ButtonDef {
            x: 20.0,
            y: 86.0,
            w: 184.0,
            h: 34.0,
            label: "SNOW",
            action: TrayAction::ToggleEffect(Weather::Snow),
            active: e.snow,
        },
        ButtonDef {
            x: 216.0,
            y: 86.0,
            w: 184.0,
            h: 34.0,
            label: "SAKURA",
            action: TrayAction::ToggleEffect(Weather::Sakura),
            active: e.sakura,
        },
        ButtonDef {
            x: 20.0,
            y: 128.0,
            w: 184.0,
            h: 34.0,
            label: "RAIN",
            action: TrayAction::ToggleEffect(Weather::Rain),
            active: e.rain,
        },
        ButtonDef {
            x: 216.0,
            y: 128.0,
            w: 184.0,
            h: 34.0,
            label: "LEAVES",
            action: TrayAction::ToggleEffect(Weather::Leaves),
            active: e.leaves,
        },
        ButtonDef {
            x: 20.0,
            y: 170.0,
            w: 184.0,
            h: 34.0,
            label: "STARFALL",
            action: TrayAction::ToggleEffect(Weather::Starfall),
            active: e.starfall,
        },
        ButtonDef {
            x: 216.0,
            y: 170.0,
            w: 184.0,
            h: 34.0,
            label: "FIREFLIES",
            action: TrayAction::ToggleEffect(Weather::Fireflies),
            active: e.fireflies,
        },
        // Lightning
        ButtonDef {
            x: 20.0,
            y: 212.0,
            w: 380.0,
            h: 30.0,
            label: "RAIN LIGHTNING",
            action: TrayAction::ToggleLightning,
            active: settings.lightning,
        },
        // Intensity
        ButtonDef {
            x: 20.0,
            y: 274.0,
            w: 120.0,
            h: 32.0,
            label: "LOW",
            action: TrayAction::SetIntensity(Intensity::Low),
            active: intensity == Intensity::Low,
        },
        ButtonDef {
            x: 150.0,
            y: 274.0,
            w: 120.0,
            h: 32.0,
            label: "MEDIUM",
            action: TrayAction::SetIntensity(Intensity::Medium),
            active: intensity == Intensity::Medium,
        },
        ButtonDef {
            x: 280.0,
            y: 274.0,
            w: 120.0,
            h: 32.0,
            label: "HIGH",
            action: TrayAction::SetIntensity(Intensity::High),
            active: intensity == Intensity::High,
        },
        // FPS
        ButtonDef {
            x: 20.0,
            y: 314.0,
            w: 184.0,
            h: 32.0,
            label: "30 FPS",
            action: TrayAction::SetFpsCap(30),
            active: settings.fps_cap == 30,
        },
        ButtonDef {
            x: 216.0,
            y: 314.0,
            w: 184.0,
            h: 32.0,
            label: "60 FPS",
            action: TrayAction::SetFpsCap(60),
            active: settings.fps_cap == 60,
        },
        // Toys
        ButtonDef {
            x: 20.0,
            y: 374.0,
            w: 120.0,
            h: 32.0,
            label: "SNOWMAN",
            action: TrayAction::SpawnToy(ToyKind::Snowman),
            active: false,
        },
        ButtonDef {
            x: 150.0,
            y: 374.0,
            w: 120.0,
            h: 32.0,
            label: "TREE",
            action: TrayAction::SpawnToy(ToyKind::Tree),
            active: false,
        },
        ButtonDef {
            x: 280.0,
            y: 374.0,
            w: 120.0,
            h: 32.0,
            label: "SLINGSHOT",
            action: TrayAction::SpawnToy(ToyKind::Slingshot),
            active: false,
        },
        // Bottom controls
        ButtonDef {
            x: 20.0,
            y: 416.0,
            w: 184.0,
            h: 32.0,
            label: if paused { "RESUME" } else { "PAUSE 1H" },
            action: TrayAction::TogglePause,
            active: paused,
        },
        ButtonDef {
            x: 216.0,
            y: 416.0,
            w: 184.0,
            h: 32.0,
            label: "QUIT",
            action: TrayAction::Quit,
            active: false,
        },
    ]
}

fn build_sprites(settings: &Settings, paused: bool) -> Vec<Sprite> {
    let mut out = Vec::with_capacity(512);
    // Dark background card
    out.push(Sprite {
        pos: [0.0, 0.0],
        size: [PANEL_W as f32, PANEL_H as f32],
        alpha: 0.96,
        variant: CELL_DOT,
    });
    // Top festive accent bar
    out.push(Sprite {
        pos: [0.0, 0.0],
        size: [PANEL_W as f32, 6.0],
        alpha: 1.0,
        variant: CELL_HAT,
    });

    debug_text::text_sprites("FROSTFALL SETTINGS", [20.0, 22.0], 2.5, &mut out);
    debug_text::text_sprites("EFFECTS", [20.0, 62.0], 1.6, &mut out);
    debug_text::text_sprites("INTENSITY AND FPS", [20.0, 252.0], 1.6, &mut out);
    debug_text::text_sprites("ADD TOY", [20.0, 354.0], 1.6, &mut out);

    for b in layout_buttons(settings, paused) {
        // Button fill
        out.push(Sprite {
            pos: [b.x, b.y],
            size: [b.w, b.h],
            alpha: if b.active { 0.92 } else { 0.16 },
            variant: if b.active { CELL_HAT } else { SOLID_VARIANT },
        });
        // Active dot indicator
        if b.active {
            out.push(Sprite {
                pos: [b.x + 10.0, b.y + b.h * 0.5 - 4.0],
                size: [8.0, 8.0],
                alpha: 1.0,
                variant: CELL_FIREFLY,
            });
        }
        let text_x = if b.active { b.x + 26.0 } else { b.x + 14.0 };
        let text_y = b.y + (b.h - 14.0) * 0.5;
        debug_text::text_sprites(b.label, [text_x, text_y], 1.8, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_stay_inside_panel() {
        let s = Settings::default();
        for b in layout_buttons(&s, false) {
            assert!(b.x >= 0.0 && b.y >= 0.0);
            assert!(b.x + b.w <= PANEL_W as f32);
            assert!(b.y + b.h <= PANEL_H as f32);
        }
        assert!(build_sprites(&s, false).len() <= 8192);
    }
}
