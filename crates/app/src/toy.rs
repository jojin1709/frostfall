//! Toy & desktop pet windows: small transparent always-on-top windows that
//! are NOT click-through, so they can be dragged and right-clicked. Every
//! clickable toy/pet is its own native window (AGENTS.md hard rule 4).
//!
//! Supported kinds:
//! - Toys: `Snowman`, `Tree` (max 3, grows in 3 stages), `Slingshot`.
//! - Animated walking pets: `Cat`, `Penguin`, `Bunny` (walk left/right along
//!   window tops or screen bottom, bounce/bob, pause idly, and turn at edges).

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

/// Edge length of a toy/pet window in physical pixels.
pub const TOY_SIZE: u32 = 96;
/// Maximum number of Christmas trees allowed at once (PHASES.md Phase 5).
pub const MAX_TREES: usize = 3;

// Atlas cells used by toys and pets (see render::Atlas layout).
const CELL_PETAL: u32 = 3;
const CELL_SOLID: u32 = 7;
const CELL_BODY: u32 = 8;
const CELL_DOT: u32 = 9;
const CELL_CARROT: u32 = 10;
const CELL_HAT: u32 = 11;
const CELL_LEAF: u32 = 12;
const CELL_FIREFLY: u32 = 14;
const CELL_SPARK: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToyKind {
    Snowman,
    Tree,
    Slingshot,
    Cat,
    Penguin,
    Bunny,
}

impl ToyKind {
    pub fn is_pet(self) -> bool {
        matches!(self, ToyKind::Cat | ToyKind::Penguin | ToyKind::Bunny)
    }

    pub fn walk_speed(self) -> i32 {
        match self {
            ToyKind::Bunny => 4,
            ToyKind::Cat => 3,
            ToyKind::Penguin => 2,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetAction {
    WalkRight,
    WalkLeft,
    Idle,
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
    // Pet animation state.
    action: PetAction,
    phase: f32,
    action_until: Instant,
    tick_count: u32,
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

        let now = Instant::now();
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
            spawned_at: now,
            stage: 1,
            action: PetAction::WalkRight,
            phase: 0.0,
            action_until: now + std::time::Duration::from_secs(4),
            tick_count: 0,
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
        let facing_right = !matches!(self.action, PetAction::WalkLeft);
        let sprites = match self.kind {
            ToyKind::Snowman => snowman_sprites(),
            ToyKind::Tree => tree_sprites(self.stage),
            ToyKind::Slingshot => slingshot_sprites(),
            ToyKind::Cat => cat_sprites(self.phase, facing_right),
            ToyKind::Penguin => penguin_sprites(self.phase, facing_right),
            ToyKind::Bunny => bunny_sprites(self.phase, facing_right),
        };
        self.renderer
            .present(gpu, &self.surface, &self.config, &self.atlas, &sprites)
    }

    /// Drop onto the nearest window top below and follow it while it moves;
    /// pets also autonomously walk left/right, bounce, pause, and turn around.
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
        let Ok(mut pos) = self.window.outer_position() else {
            return;
        };

        // Autonomous walking / idle behavior for pets.
        if self.kind.is_pet() {
            self.tick_count = self.tick_count.wrapping_add(1);
            let now = Instant::now();
            if now >= self.action_until {
                self.action = next_pet_action(self.action, self.tick_count);
                let dur_secs = match self.action {
                    PetAction::Idle => 2,
                    _ => 4 + (self.tick_count as u64 % 3),
                };
                self.action_until = now + std::time::Duration::from_secs(dur_secs);
            }

            let speed = self.kind.walk_speed();
            let dx = match self.action {
                PetAction::WalkRight => speed,
                PetAction::WalkLeft => -speed,
                PetAction::Idle => 0,
            };
            let min_x = 0;
            let max_x = (screen.width as i32 - size).max(0);
            let mut next_x = pos.x + dx;
            if next_x <= min_x {
                next_x = min_x;
                self.action = PetAction::WalkRight;
            } else if next_x >= max_x {
                next_x = max_x;
                self.action = PetAction::WalkLeft;
            }
            pos.x = next_x;
            if dx != 0 {
                self.phase += if self.kind == ToyKind::Bunny {
                    0.55
                } else {
                    0.35
                };
                self.dirty = true;
                self.window.request_redraw();
            }
        }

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
                .filter(|w| w.rect.y >= pos.y + size - 16)
                .min_by_key(|w| w.rect.y)
                .map(|w| (w.id, w.rect.y))
        });

        let target_y = match candidate {
            Some((id, top)) => {
                self.riding = Some(id);
                top - size + 10
            }
            None => {
                self.riding = None;
                (screen.height as i32 - size - 48).max(0)
            }
        };
        let new_pos = PhysicalPosition::new(pos.x, target_y);
        if self.window.outer_position().ok() != Some(new_pos) {
            self.window.set_outer_position(new_pos);
        }
    }
}

pub fn next_pet_action(current: PetAction, seed: u32) -> PetAction {
    match current {
        PetAction::Idle => {
            if seed.is_multiple_of(2) {
                PetAction::WalkRight
            } else {
                PetAction::WalkLeft
            }
        }
        PetAction::WalkRight => {
            if seed.is_multiple_of(3) {
                PetAction::Idle
            } else {
                PetAction::WalkLeft
            }
        }
        PetAction::WalkLeft => {
            if seed.is_multiple_of(3) {
                PetAction::Idle
            } else {
                PetAction::WalkRight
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

/// Right-click menu shared by all toys/pets.
pub struct ToyMenu {
    menu: Menu,
    remove: MenuItem,
}

impl ToyMenu {
    pub fn new() -> anyhow::Result<Self> {
        let menu = Menu::new();
        let remove = MenuItem::new("Remove toy / pet", true, None);
        menu.append(&remove)?;
        Ok(Self { menu, remove })
    }

    pub fn remove_id(&self) -> MenuId {
        self.remove.id().clone()
    }
}

/// Owns every toy and desktop pet window.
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

    pub fn clear_all(&mut self) {
        self.toys.clear();
        self.menu_toy = None;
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

    /// Handle a window event. Returns true when a toy/pet consumed it.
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

    pub fn follow_cursor(&mut self, cursor: Option<(i32, i32)>) {
        for toy in &mut self.toys {
            toy.follow_cursor(cursor);
        }
    }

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

    pub fn update(&mut self, windows: &[TrackedWindow], screen: PhysicalSize<u32>) {
        for toy in &mut self.toys {
            toy.ride(windows, screen);
        }
    }
}

/// Helper to push a quad with horizontal flip support when facing left.
#[allow(clippy::too_many_arguments)]
fn push_flipped(
    out: &mut Vec<Sprite>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    variant: u32,
    alpha: f32,
    facing_right: bool,
) {
    let px = if facing_right {
        x
    } else {
        TOY_SIZE as f32 - x - w
    };
    out.push(Sprite {
        pos: [px, y],
        size: [w, h],
        alpha,
        variant,
    });
}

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
    quad([26.0, 42.0], [44.0, 8.0], CELL_HAT, 1.0);
    quad([28.0, 0.0], [40.0, 14.0], CELL_HAT, 1.0);
    quad([20.0, 11.0], [56.0, 6.0], CELL_SOLID, 0.98);
    quad([36.0, 26.0], [7.0, 7.0], CELL_DOT, 1.0);
    quad([53.0, 26.0], [7.0, 7.0], CELL_DOT, 1.0);
    quad([44.0, 30.0], [12.0, 11.0], CELL_CARROT, 1.0);
    quad([45.0, 54.0], [6.0, 6.0], CELL_DOT, 1.0);
    quad([45.0, 66.0], [6.0, 6.0], CELL_DOT, 1.0);
    quad([45.0, 78.0], [6.0, 6.0], CELL_DOT, 1.0);
    out
}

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
    quad([42.0, 78.0], [12.0, 16.0], CELL_DOT, 0.95);
    quad([16.0, 58.0], [64.0, 24.0], CELL_BODY, 0.85);
    if stage >= 2 {
        quad([24.0, 38.0], [48.0, 24.0], CELL_BODY, 0.9);
        quad([28.0, 60.0], [10.0, 10.0], CELL_HAT, 0.95);
        quad([58.0, 60.0], [10.0, 10.0], CELL_FIREFLY, 0.95);
    }
    if stage >= 3 {
        quad([32.0, 20.0], [32.0, 22.0], CELL_BODY, 0.95);
        quad([38.0, 40.0], [9.0, 9.0], CELL_CARROT, 0.95);
        quad([50.0, 42.0], [9.0, 9.0], CELL_HAT, 0.95);
        quad([39.0, 4.0], [18.0, 18.0], CELL_SPARK, 1.0);
    }
    out
}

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

/// Animated ginger cat wearing a tiny Santa hat, wagging tail & stepping paws.
fn cat_sprites(phase: f32, right: bool) -> Vec<Sprite> {
    let bob = (phase.sin() * 2.5).abs();
    let step = phase.sin() * 4.0;
    let mut out = Vec::with_capacity(11);
    // Tail
    push_flipped(
        &mut out,
        10.0,
        48.0 - bob + step * 0.5,
        14.0,
        22.0,
        CELL_LEAF,
        0.98,
        right,
    );
    // Body
    push_flipped(
        &mut out,
        22.0,
        46.0 - bob,
        48.0,
        34.0,
        CELL_LEAF,
        1.0,
        right,
    );
    // Stepping paws
    push_flipped(
        &mut out,
        26.0 + step,
        76.0,
        11.0,
        14.0,
        CELL_BODY,
        0.98,
        right,
    );
    push_flipped(
        &mut out,
        54.0 - step,
        76.0,
        11.0,
        14.0,
        CELL_BODY,
        0.98,
        right,
    );
    // Head + ears
    push_flipped(
        &mut out,
        46.0,
        20.0 - bob,
        34.0,
        32.0,
        CELL_LEAF,
        1.0,
        right,
    );
    push_flipped(
        &mut out,
        48.0,
        11.0 - bob,
        11.0,
        13.0,
        CELL_LEAF,
        1.0,
        right,
    );
    push_flipped(
        &mut out,
        67.0,
        11.0 - bob,
        11.0,
        13.0,
        CELL_LEAF,
        1.0,
        right,
    );
    // Santa hat accent
    push_flipped(&mut out, 46.0, 6.0 - bob, 24.0, 10.0, CELL_HAT, 1.0, right);
    push_flipped(
        &mut out,
        42.0,
        12.0 - bob,
        30.0,
        5.0,
        CELL_SOLID,
        0.98,
        right,
    );
    // Face
    push_flipped(&mut out, 66.0, 30.0 - bob, 6.0, 6.0, CELL_DOT, 1.0, right);
    push_flipped(&mut out, 74.0, 35.0 - bob, 5.0, 5.0, CELL_PETAL, 1.0, right);
    out
}

/// Animated waddling penguin with red scarf.
fn penguin_sprites(phase: f32, right: bool) -> Vec<Sprite> {
    let bob = (phase.sin() * 2.0).abs();
    let waddle = phase.sin() * 3.5;
    let mut out = Vec::with_capacity(9);
    // Feet
    push_flipped(
        &mut out,
        28.0 + waddle,
        78.0,
        14.0,
        10.0,
        CELL_CARROT,
        1.0,
        right,
    );
    push_flipped(
        &mut out,
        52.0 - waddle,
        78.0,
        14.0,
        10.0,
        CELL_CARROT,
        1.0,
        right,
    );
    // Body
    push_flipped(&mut out, 22.0, 26.0 - bob, 50.0, 56.0, CELL_DOT, 1.0, right);
    // Belly
    push_flipped(
        &mut out,
        32.0,
        38.0 - bob,
        32.0,
        38.0,
        CELL_BODY,
        0.98,
        right,
    );
    // Scarf
    push_flipped(&mut out, 28.0, 38.0 - bob, 40.0, 8.0, CELL_HAT, 1.0, right);
    // Beak & eye
    push_flipped(
        &mut out,
        62.0,
        30.0 - bob,
        12.0,
        8.0,
        CELL_CARROT,
        1.0,
        right,
    );
    push_flipped(&mut out, 54.0, 26.0 - bob, 6.0, 6.0, CELL_SOLID, 1.0, right);
    push_flipped(&mut out, 56.0, 27.0 - bob, 3.0, 3.0, CELL_DOT, 1.0, right);
    // Hat pom
    push_flipped(&mut out, 34.0, 14.0 - bob, 26.0, 12.0, CELL_HAT, 1.0, right);
    out
}

/// Animated hopping bunny with floppy pink ears.
fn bunny_sprites(phase: f32, right: bool) -> Vec<Sprite> {
    let hop = (phase.sin() * 7.0).abs();
    let mut out = Vec::with_capacity(9);
    // Fluffy tail
    push_flipped(
        &mut out,
        16.0,
        58.0 - hop,
        16.0,
        16.0,
        CELL_BODY,
        0.98,
        right,
    );
    // Body
    push_flipped(
        &mut out,
        24.0,
        46.0 - hop,
        46.0,
        38.0,
        CELL_BODY,
        0.99,
        right,
    );
    // Head
    push_flipped(
        &mut out,
        42.0,
        22.0 - hop,
        34.0,
        32.0,
        CELL_BODY,
        0.99,
        right,
    );
    // Ears
    push_flipped(
        &mut out,
        46.0,
        4.0 - hop,
        10.0,
        22.0,
        CELL_BODY,
        0.99,
        right,
    );
    push_flipped(
        &mut out,
        48.0,
        7.0 - hop,
        6.0,
        16.0,
        CELL_PETAL,
        0.95,
        right,
    );
    push_flipped(
        &mut out,
        60.0,
        6.0 - hop,
        10.0,
        22.0,
        CELL_BODY,
        0.99,
        right,
    );
    push_flipped(
        &mut out,
        62.0,
        9.0 - hop,
        6.0,
        16.0,
        CELL_PETAL,
        0.95,
        right,
    );
    // Eye & pink nose
    push_flipped(&mut out, 62.0, 32.0 - hop, 6.0, 6.0, CELL_DOT, 1.0, right);
    push_flipped(&mut out, 70.0, 37.0 - hop, 5.0, 5.0, CELL_PETAL, 1.0, right);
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

    #[test]
    fn pets_walk_and_change_actions() {
        assert!(ToyKind::Cat.is_pet());
        assert!(ToyKind::Penguin.is_pet());
        assert!(ToyKind::Bunny.is_pet());
        assert!(!ToyKind::Snowman.is_pet());
        assert!(!cat_sprites(0.5, true).is_empty());
        assert!(!penguin_sprites(0.5, false).is_empty());
        assert!(!bunny_sprites(0.5, true).is_empty());
        assert_eq!(next_pet_action(PetAction::Idle, 2), PetAction::WalkRight);
        assert_eq!(next_pet_action(PetAction::WalkRight, 3), PetAction::Idle);
    }
}
