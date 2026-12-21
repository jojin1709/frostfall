//! Toy windows: small transparent always-on-top windows that are NOT
//! click-through, so they can be dragged and right-clicked. Every clickable
//! toy is its own native window (AGENTS.md hard rule 4).
//!
//! Phase 5 supports three toy kinds:
//! - `Snowman`: rolls on double-click / rides window tops.
//! - `Tree`: max 3 Christmas trees, grows through visible stages over time.
//! - `Slingshot`: candy-cane slingshot desktop toy.

use std::sync::Arc;
use std::time::Instant;

use muda::{Menu, MenuId, MenuItem};
use platform::{OverlayHost, TrackedWindow};
use render::{wgpu, Atlas, Gpu, QuadRenderer};
use sim::Sprite;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId, WindowLevel};

/// Edge length of a toy window in physical pixels.
pub const TOY_SIZE: u32 = 96;
/// Maximum number of Christmas trees allowed at once (PHASES.md Phase 5).
pub const MAX_TREES: usize = 3;

// Atlas cells used by toys (see render::Atlas layout).
const CELL_SOLID: u32 = 7;
const CELL_BODY: u32 = 8;
const CELL_DOT: u32 = 9;
const CELL_CARROT: u32 = 10;
const CELL_HAT: u32 = 11;
const CELL_FIREFLY: u32 = 14;
const CELL_SPARK: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToyKind {
    Snowman,
    Tree,
    Slingshot,
}

pub struct ToyWindow {
    pub window: Arc<Window>,
    pub kind: ToyKind,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: QuadRenderer,
    atlas: Atlas,
    riding: Option<u64>,
    /// Offset from toy window origin to cursor while dragging (non-blocking).
    dragging: Option<(i32, i32)>,
    dirty: bool,
    spawned_at: Instant,
    stage: u8,
}

impl ToyWindow {
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: &Gpu,
        host: &dyn OverlayHost,
        kind: ToyKind,
        pos: PhysicalPosition<i32>,
    ) -> anyhow::Result<Self> {
        let attrs = Window::default_attributes()
            .with_title("Frostfall Toy")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_inner_size(PhysicalSize::new(TOY_SIZE, TOY_SIZE))
            .with_position(pos)
            .with_active(false)
            .with_visible(false);
        let window = Arc::new(event_loop.create_window(attrs)?);

        let surface = gpu.instance.create_surface(window.clone())?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let mut config = surface
            .get_default_config(&gpu.adapter, TOY_SIZE, TOY_SIZE)
            .ok_or_else(|| anyhow::anyhow!("toy surface is not supported"))?;
        if caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
        {
            config.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&gpu.device, &config);

        let atlas = Atlas::new();
        let renderer = QuadRenderer::new(&gpu.device, &gpu.queue, config.format, &atlas);

        window.set_visible(true);
        host.prepare_toy_window(&window);

        Ok(Self {
            window,
            kind,
            surface,
            config,
            renderer,
            atlas,
            riding: None,
            dragging: None,
            dirty: true,
            spawned_at: Instant::now(),
            stage: 1,
        })
    }

    /// Handle an event for this toy. Returns true when it was consumed.
    pub fn on_window_event(
        &mut self,
        event: &WindowEvent,
        menu: &ToyMenu,
        cursor: Option<(i32, i32)>,
    ) -> bool {
        match event {
            WindowEvent::RedrawRequested => {
                self.dirty = true;
                true
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                // Non-blocking drag: never call `drag_window()` because its
                // modal Win32 loop freezes the snow overlay event loop.
                self.riding = None;
                if let (Some((cx, cy)), Ok(pos)) = (cursor, self.window.outer_position()) {
                    self.dragging = Some((cx - pos.x, cy - pos.y));
                }
                true
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.dragging = None;
                true
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                platform::show_context_menu(&menu.menu, &self.window);
                true
            }
            _ => false,
        }
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    /// Move the toy smoothly toward the cursor while dragging.
    pub fn follow_cursor(&mut self, cursor: Option<(i32, i32)>) {
        if let (Some((ox, oy)), Some((cx, cy))) = (self.dragging, cursor) {
            let new_pos = PhysicalPosition::new(cx - ox, cy - oy);
            if self.window.outer_position().ok() != Some(new_pos) {
                self.window.set_outer_position(new_pos);
            }
        }
    }

    pub fn render(&mut self, gpu: &Gpu) -> anyhow::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        self.dirty = false;
        let sprites = match self.kind {
            ToyKind::Snowman => snowman_sprites(),
            ToyKind::Tree => tree_sprites(self.stage),
            ToyKind::Slingshot => slingshot_sprites(),
        };
        self.renderer
            .present(gpu, &self.surface, &self.config, &self.atlas, &sprites)
    }

    /// Drop onto the nearest window top below and follow it while it moves;
    /// otherwise rest at the bottom of the screen.
    pub fn ride(&mut self, windows: &[TrackedWindow], screen: PhysicalSize<u32>) {
        if self.kind == ToyKind::Tree {
            let next_stage = tree_stage_for_elapsed(self.spawned_at.elapsed().as_secs());
            if next_stage != self.stage {
                self.stage = next_stage;
                self.dirty = true;
                self.window.request_redraw();
            }
        }

        if self.dragging.is_some() {
            return;
        }
        let size = TOY_SIZE as i32;
        let Ok(pos) = self.window.outer_position() else {
            return;
        };
        let center_x = pos.x + size / 2;

        let same = self.riding.and_then(|id| {
            windows
                .iter()
                .find(|w| w.id == id)
                .filter(|w| spans(w, center_x))
                .map(|w| (w.id, w.rect.y))
        });
        let candidate = same.or_else(|| {
            windows
                .iter()
                .filter(|w| spans(w, center_x))
                .filter(|w| w.rect.y >= pos.y + size - 12)
                .min_by_key(|w| w.rect.y)
                .map(|w| (w.id, w.rect.y))
        });

        match candidate {
            Some((id, top)) => {
                self.riding = Some(id);
                let new_pos = PhysicalPosition::new(pos.x, top - size + 10);
                if new_pos != pos {
                    self.window.set_outer_position(new_pos);
                }
            }
            None => {
                self.riding = None;
                let floor_y = (screen.height as i32 - size - 48).max(0);
                if pos.y != floor_y {
                    self.window
                        .set_outer_position(PhysicalPosition::new(pos.x, floor_y));
                }
            }
        }
    }
}

/// Tree growth stage (1..=3) based on elapsed age.
pub fn tree_stage_for_elapsed(secs: u64) -> u8 {
    if secs >= 120 {
        3
    } else if secs >= 45 {
        2
    } else {
        1
    }
}

fn spans(window: &TrackedWindow, x: i32) -> bool {
    x >= window.rect.x && x < window.rect.x + window.rect.width as i32
}

/// Right-click menu shared by all toys (Remove acts on the toy whose menu
/// was opened last).
pub struct ToyMenu {
    menu: Menu,
    remove: MenuItem,
}

impl ToyMenu {
    pub fn new() -> anyhow::Result<Self> {
        let menu = Menu::new();
        let remove = MenuItem::new("Remove toy", true, None);
        menu.append(&remove)?;
        Ok(Self { menu, remove })
    }

    pub fn remove_id(&self) -> MenuId {
        self.remove.id().clone()
    }
}

/// Owns every toy window.
pub struct ToyManager {
    toys: Vec<ToyWindow>,
    menu: ToyMenu,
    menu_toy: Option<usize>,
}

impl ToyManager {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            toys: Vec::new(),
            menu: ToyMenu::new()?,
            menu_toy: None,
        })
    }

    pub fn len(&self) -> usize {
        self.toys.len()
    }

    pub fn tree_count(&self) -> usize {
        self.toys.iter().filter(|t| t.kind == ToyKind::Tree).count()
    }

    pub fn spawn(
        &mut self,
        event_loop: &ActiveEventLoop,
        gpu: &Gpu,
        host: &dyn OverlayHost,
        kind: ToyKind,
        pos: PhysicalPosition<i32>,
    ) -> anyhow::Result<()> {
        if kind == ToyKind::Tree && self.tree_count() >= MAX_TREES {
            tracing::info!("max christmas trees ({MAX_TREES}) already placed");
            return Ok(());
        }
        let toy = ToyWindow::new(event_loop, gpu, host, kind, pos)?;
        toy.window.request_redraw();
        self.toys.push(toy);
        Ok(())
    }

    pub fn spawn_default(
        &mut self,
        event_loop: &ActiveEventLoop,
        gpu: &Gpu,
        host: &dyn OverlayHost,
        screen: PhysicalSize<u32>,
    ) -> anyhow::Result<()> {
        let x = screen.width as i32 / 2 - TOY_SIZE as i32 / 2;
        let y = screen.height as i32 - TOY_SIZE as i32 - 120;
        self.spawn(
            event_loop,
            gpu,
            host,
            ToyKind::Snowman,
            PhysicalPosition::new(x, y),
        )
    }

    /// Handle a window event. Returns true when a toy consumed it.
    pub fn window_event(
        &mut self,
        gpu: &Gpu,
        window_id: WindowId,
        event: &WindowEvent,
        cursor: Option<(i32, i32)>,
    ) -> bool {
        let Some(index) = self.toys.iter().position(|t| t.window.id() == window_id) else {
            return false;
        };
        if matches!(
            event,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            }
        ) {
            self.menu_toy = Some(index);
        }
        let toy = &mut self.toys[index];
        let consumed = toy.on_window_event(event, &self.menu, cursor);
        if matches!(event, WindowEvent::RedrawRequested) {
            if let Err(err) = toy.render(gpu) {
                tracing::warn!("toy frame failed: {err:#}");
            }
        }
        consumed
    }

    pub fn is_dragging(&self) -> bool {
        self.toys.iter().any(|t| t.is_dragging())
    }

    /// Smoothly drag any held toy without blocking the event loop.
    pub fn follow_cursor(&mut self, cursor: Option<(i32, i32)>) {
        for toy in &mut self.toys {
            toy.follow_cursor(cursor);
        }
    }

    /// Handle a menu selection. Returns true when a toy consumed it.
    pub fn menu_event(&mut self, id: &MenuId) -> bool {
        if *id != self.menu.remove_id() {
            return false;
        }
        if let Some(index) = self.menu_toy.take() {
            if index < self.toys.len() {
                self.toys.remove(index);
                return true;
            }
        }
        false
    }

    /// Track the window layout: every toy rides a window top when possible,
    /// otherwise rests at the bottom of the screen.
    pub fn update(&mut self, windows: &[TrackedWindow], screen: PhysicalSize<u32>) {
        for toy in &mut self.toys {
            toy.ride(windows, screen);
        }
    }
}

/// The snowman: stacked circles, hat, eyes, carrot nose, scarf and buttons.
fn snowman_sprites() -> Vec<Sprite> {
    let mut out = Vec::with_capacity(11);
    let mut quad = |pos: [f32; 2], size: [f32; 2], variant: u32, alpha: f32| {
        out.push(Sprite {
            pos,
            size,
            alpha,
            variant,
        })
    };
    quad([16.0, 42.0], [64.0, 52.0], CELL_BODY, 0.98);
    quad([26.0, 14.0], [44.0, 38.0], CELL_BODY, 0.98);
    quad([26.0, 42.0], [44.0, 8.0], CELL_HAT, 1.0); // scarf
    quad([28.0, 0.0], [40.0, 14.0], CELL_HAT, 1.0); // hat top
    quad([20.0, 11.0], [56.0, 6.0], CELL_SOLID, 0.98); // hat brim
    quad([36.0, 26.0], [7.0, 7.0], CELL_DOT, 1.0);
    quad([53.0, 26.0], [7.0, 7.0], CELL_DOT, 1.0);
    quad([44.0, 30.0], [12.0, 11.0], CELL_CARROT, 1.0);
    quad([45.0, 54.0], [6.0, 6.0], CELL_DOT, 1.0);
    quad([45.0, 66.0], [6.0, 6.0], CELL_DOT, 1.0);
    quad([45.0, 78.0], [6.0, 6.0], CELL_DOT, 1.0);
    out
}

/// Christmas tree with 3 growth stages, ornaments, glowing lights and a star.
fn tree_sprites(stage: u8) -> Vec<Sprite> {
    let mut out = Vec::with_capacity(12);
    let mut quad = |pos: [f32; 2], size: [f32; 2], variant: u32, alpha: f32| {
        out.push(Sprite {
            pos,
            size,
            alpha,
            variant,
        })
    };
    // Trunk
    quad([42.0, 78.0], [12.0, 16.0], CELL_DOT, 0.95);
    // Lower tier
    quad([16.0, 58.0], [64.0, 24.0], CELL_BODY, 0.85);
    if stage >= 2 {
        // Middle tier + ornaments
        quad([24.0, 38.0], [48.0, 24.0], CELL_BODY, 0.9);
        quad([28.0, 60.0], [10.0, 10.0], CELL_HAT, 0.95);
        quad([58.0, 60.0], [10.0, 10.0], CELL_FIREFLY, 0.95);
    }
    if stage >= 3 {
        // Top tier + candy lights + golden star
        quad([32.0, 20.0], [32.0, 22.0], CELL_BODY, 0.95);
        quad([38.0, 40.0], [9.0, 9.0], CELL_CARROT, 0.95);
        quad([50.0, 42.0], [9.0, 9.0], CELL_HAT, 0.95);
        quad([39.0, 4.0], [18.0, 18.0], CELL_SPARK, 1.0);
    }
    out
}

/// Candy-cane slingshot toy with a loaded snowball.
fn slingshot_sprites() -> Vec<Sprite> {
    let mut out = Vec::with_capacity(6);
    let mut quad = |pos: [f32; 2], size: [f32; 2], variant: u32, alpha: f32| {
        out.push(Sprite {
            pos,
            size,
            alpha,
            variant,
        })
    };
    quad([42.0, 48.0], [12.0, 44.0], CELL_HAT, 1.0);
    quad([22.0, 22.0], [14.0, 36.0], CELL_HAT, 1.0);
    quad([60.0, 22.0], [14.0, 36.0], CELL_HAT, 1.0);
    quad([32.0, 26.0], [32.0, 5.0], CELL_SOLID, 0.9);
    quad([36.0, 16.0], [24.0, 24.0], CELL_BODY, 0.98);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use platform::WindowRect;

    fn window(id: u64, x: i32, y: i32, w: u32) -> TrackedWindow {
        TrackedWindow {
            id,
            rect: WindowRect {
                x,
                y,
                width: w,
                height: 200,
            },
        }
    }

    #[test]
    fn spans_checks_horizontal_range() {
        let w = window(1, 100, 0, 200);
        assert!(spans(&w, 100));
        assert!(spans(&w, 299));
        assert!(!spans(&w, 300));
        assert!(!spans(&w, 99));
    }

    #[test]
    fn snowman_has_expected_quads() {
        let sprites = snowman_sprites();
        assert_eq!(sprites.len(), 11);
        assert!(sprites.iter().any(|s| s.variant == CELL_HAT));
        assert!(sprites.iter().all(|s| s.size[0] > 0.0 && s.size[1] > 0.0));
    }

    #[test]
    fn tree_grows_across_stages() {
        assert_eq!(tree_stage_for_elapsed(0), 1);
        assert_eq!(tree_stage_for_elapsed(60), 2);
        assert_eq!(tree_stage_for_elapsed(180), 3);
        assert!(tree_sprites(1).len() < tree_sprites(2).len());
        assert!(tree_sprites(2).len() < tree_sprites(3).len());
    }

    #[test]
    fn slingshot_has_snowball() {
        let sprites = slingshot_sprites();
        assert!(sprites.iter().any(|s| s.variant == CELL_BODY));
        assert!(sprites.iter().any(|s| s.variant == CELL_HAT));
    }
}
