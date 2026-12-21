//! Application shell: winit event loop, per-monitor overlays, tray menu,
//! settings, toy windows, pause states and the frame pacing logic.

use std::sync::Arc;
use std::time::{Duration, Instant};

use muda::{MenuEvent, MenuId};
use platform::{CursorProvider, FullscreenDetector, OverlayHost, WindowTracker};
use render::Gpu;
use sim::{Intensity, RectI, Weather, WindowInfo};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

use crate::overlay::{self, OverlayWindow};
use crate::settings::{IntensitySetting, Settings};
use crate::settings_ui::SettingsWindow;
use crate::toy::{ToyKind, ToyManager};
use crate::tray::TrayMenu;

/// Actions triggered from the tray menu or settings studio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    OpenSettings,
    ToggleEffect(Weather),
    ToggleLightning,
    SetIntensity(Intensity),
    SpawnToy(ToyKind),
    ClearToys,
    ApplyWallpaper(usize),
    SetFpsCap(u32),
    TogglePause,
    Quit,
}

/// Events pushed into the winit loop from other threads (menus).
#[derive(Clone, Debug)]
pub enum UserEvent {
    Menu(MenuId),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AppOptions {
    pub debug: bool,
    pub fake_monitor: bool,
    /// Start with effects paused (used to measure idle CPU).
    pub paused: bool,
}

pub fn run(opts: AppOptions) -> anyhow::Result<()> {
    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let mut app = FrostfallApp::new(opts, proxy);
    event_loop.run_app(&mut app)?;
    Ok(())
}

pub struct FrostfallApp {
    opts: AppOptions,
    proxy: EventLoopProxy<UserEvent>,
    gpu: Option<Gpu>,
    host: Box<dyn OverlayHost>,
    detector: Box<dyn FullscreenDetector>,
    tracker: Box<dyn WindowTracker>,
    cursor: Box<dyn CursorProvider>,
    overlays: Vec<OverlayWindow>,
    toys: Option<ToyManager>,
    settings_win: Option<SettingsWindow>,
    tray: Option<TrayMenu>,
    settings: Settings,
    /// `--paused`: dev flag for idle-CPU measurement.
    paused: bool,
    /// Timed pause ("Pause 1 hour").
    paused_until: Option<Instant>,
    fullscreen: bool,
    last_windows: Vec<WindowInfo>,
    screen: PhysicalSize<u32>,
    next_frame: Instant,
    next_log: Instant,
    next_poll: Instant,
    next_track: Instant,
    frame_interval: Duration,
}

impl FrostfallApp {
    pub fn new(opts: AppOptions, proxy: EventLoopProxy<UserEvent>) -> Self {
        let mut settings = Settings::load();
        if platform::reduce_motion() {
            settings.intensity = IntensitySetting::Low;
            settings.lightning = false;
        }
        if let Some(dir) = &settings.pack_dir {
            match assets::load_pack(dir) {
                Ok(pack) => tracing::info!(
                    name = %pack.manifest.pack.name,
                    sprites = pack.manifest.sprites.len(),
                    "validated custom pack"
                ),
                Err(err) => tracing::warn!(
                    path = %dir.display(),
                    "invalid pack, falling back to procedural atlas: {err}"
                ),
            }
        }
        Self {
            opts,
            proxy,
            gpu: None,
            host: platform::overlay_host(),
            detector: platform::fullscreen_detector(),
            tracker: platform::window_tracker(),
            cursor: platform::cursor_provider(),
            overlays: Vec::new(),
            toys: None,
            settings_win: None,
            tray: None,
            frame_interval: Duration::from_secs_f64(1.0 / settings.fps_cap as f64),
            settings,
            paused: opts.paused,
            paused_until: None,
            fullscreen: false,
            last_windows: Vec::new(),
            screen: PhysicalSize::new(1920, 1080),
            next_frame: Instant::now(),
            next_log: Instant::now(),
            next_poll: Instant::now(),
            next_track: Instant::now(),
        }
    }

    /// Any pause source active means the render loop stops entirely.
    fn pause_active(&self) -> bool {
        self.paused
            || self
                .paused_until
                .is_some_and(|until| Instant::now() < until)
            || (self.settings.pause_on_fullscreen && self.fullscreen)
            || !self.settings.effects.any()
    }

    fn init(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let gpu = Gpu::new()?;
        let mut rects = overlay::rects_from_monitors(event_loop.available_monitors());
        if let Some(primary) = rects.first().cloned() {
            self.screen = PhysicalSize::new(primary.width.max(1), primary.height.max(1));
            if self.opts.fake_monitor {
                rects.push(overlay::fake_monitor_rect(&primary));
            }
        }
        for rect in rects {
            self.overlays.push(OverlayWindow::new(
                event_loop,
                &gpu,
                self.host.as_ref(),
                rect,
                &self.settings,
            )?);
        }
        self.tray = Some(TrayMenu::new(&self.settings)?);

        // One global menu handler: forward every selection as a UserEvent so
        // tray and toy menus never fight over the handler.
        let proxy = self.proxy.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let _ = proxy.send_event(UserEvent::Menu(event.id));
        })));

        let mut toys = ToyManager::new()?;
        toys.spawn_default(event_loop, &gpu, self.host.as_ref(), self.screen)?;
        self.toys = Some(toys);

        // Open the native Settings control panel on launch so users can
        // immediately customize effects, intensity, FPS, and toys.
        if !self.opts.paused {
            if let Ok(win) = SettingsWindow::new(event_loop, &gpu) {
                self.settings_win = Some(win);
            }
        }

        self.gpu = Some(gpu);
        Ok(())
    }

    fn apply_action(&mut self, event_loop: &ActiveEventLoop, action: TrayAction) {
        match action {
            TrayAction::OpenSettings => {
                if let Some(win) = &self.settings_win {
                    win.window.focus_window();
                } else if let Some(gpu) = &self.gpu {
                    match SettingsWindow::new(event_loop, gpu) {
                        Ok(win) => self.settings_win = Some(win),
                        Err(err) => tracing::warn!("could not open settings window: {err:#}"),
                    }
                }
                return;
            }
            TrayAction::ToggleEffect(weather) => {
                let enabled = !self.settings.effects.enabled(weather);
                self.settings.effects.set(weather, enabled);
                for overlay in &mut self.overlays {
                    overlay.set_effect(weather, enabled);
                }
            }
            TrayAction::ToggleLightning => {
                self.settings.lightning = !self.settings.lightning;
                for overlay in &mut self.overlays {
                    overlay.set_lightning(self.settings.lightning);
                }
            }
            TrayAction::SpawnToy(kind) => {
                if let (Some(gpu), Some(toys)) = (&self.gpu, &mut self.toys) {
                    let offset = (toys.len() as i32 % 5) * 28;
                    let pos = PhysicalPosition::new(
                        self.screen.width as i32 / 2 - 48 + offset,
                        self.screen.height as i32 - 220,
                    );
                    if let Err(err) = toys.spawn(event_loop, gpu, self.host.as_ref(), kind, pos) {
                        tracing::warn!("could not spawn toy: {err:#}");
                    }
                }
            }
            TrayAction::ClearToys => {
                if let Some(toys) = &mut self.toys {
                    toys.clear_all();
                }
            }
            TrayAction::ApplyWallpaper(idx) => {
                match crate::settings_ui::resolve_wallpaper_path(idx) {
                    Ok(path) => {
                        let setter = platform::wallpaper_setter();
                        if let Err(err) = setter.set_wallpaper(&path) {
                            tracing::warn!("could not apply wallpaper: {err}");
                        }
                    }
                    Err(err) => tracing::warn!("could not generate wallpaper: {err:#}"),
                }
            }
            TrayAction::SetIntensity(intensity) => {
                self.settings.intensity = IntensitySetting::from(intensity);
                for overlay in &mut self.overlays {
                    overlay.set_intensity(intensity);
                }
            }
            TrayAction::SetFpsCap(cap) => {
                self.settings.fps_cap = cap;
                self.frame_interval = Duration::from_secs_f64(1.0 / cap as f64);
                for overlay in &mut self.overlays {
                    overlay.set_fps_cap(cap);
                }
            }
            TrayAction::TogglePause => {
                self.paused_until = if self.paused_until.is_some() {
                    None
                } else {
                    Some(Instant::now() + Duration::from_secs(3600))
                };
            }
            TrayAction::Quit => {
                tracing::info!("quit requested from tray");
                event_loop.exit();
                return;
            }
        }
        if let Some(tray) = &self.tray {
            tray.sync(&self.settings, self.paused || self.paused_until.is_some());
        }
        if let Some(win) = &mut self.settings_win {
            win.mark_dirty();
        }
        if let Err(err) = self.settings.save() {
            tracing::warn!("could not save settings: {err:#}");
        }
        self.next_frame = Instant::now();
        for overlay in &self.overlays {
            overlay.window.request_redraw();
        }
    }

    fn poll_windows(&mut self) {
        let snapshot = self.tracker.snapshot();
        let windows: Vec<WindowInfo> = snapshot
            .iter()
            .map(|w| WindowInfo {
                id: w.id,
                rect: RectI::new(w.rect.x, w.rect.y, w.rect.width, w.rect.height),
            })
            .collect();
        if windows == self.last_windows {
            return;
        }
        self.last_windows = windows;
        for overlay in &mut self.overlays {
            overlay.set_windows(&self.last_windows);
        }
        if let Some(toys) = &mut self.toys {
            toys.update(&snapshot, self.screen);
        }
    }
}

impl ApplicationHandler<UserEvent> for FrostfallApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() {
            if let Err(err) = self.init(event_loop) {
                eprintln!("fatal: {err:#}");
                event_loop.exit();
                return;
            }
        }
        // Always draw one frame, even when starting paused, so the overlay is
        // visible and can be verified.
        for overlay in &self.overlays {
            overlay.window.request_redraw();
        }
        self.next_frame = Instant::now() + self.frame_interval;
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(gpu) = &self.gpu else {
            return;
        };

        // Handle on-demand Settings control panel events.
        if self.settings_win.as_ref().map(|w| w.id()) == Some(window_id) {
            let paused = self.paused || self.paused_until.is_some();
            let (close, action) = if let Some(win) = &mut self.settings_win {
                win.on_event(&event, &self.settings, paused)
            } else {
                (false, None)
            };
            if close {
                self.settings_win = None;
                return;
            }
            if matches!(event, WindowEvent::RedrawRequested) {
                let toy_count = self.toys.as_ref().map(|t| t.len()).unwrap_or(0);
                if let Some(win) = &mut self.settings_win {
                    if let Err(err) = win.render(gpu, &self.settings, paused, toy_count) {
                        tracing::warn!("settings render failed: {err:#}");
                    }
                }
            }
            if let Some(action) = action {
                self.apply_action(event_loop, action);
            }
            return;
        }

        let cursor = self.cursor.cursor_pos();
        if let Some(toys) = &mut self.toys {
            if toys.window_event(gpu, window_id, &event, cursor) {
                return;
            }
        }
        let debug = self.opts.debug;
        let Some(overlay) = self
            .overlays
            .iter_mut()
            .find(|o| o.window.id() == window_id)
        else {
            return;
        };
        match event {
            WindowEvent::RedrawRequested => {
                if let Err(err) = overlay.render(gpu, debug) {
                    tracing::warn!("frame failed: {err:#}");
                }
            }
            WindowEvent::Resized(size) => overlay.resize(gpu, self.host.as_ref(), size),
            WindowEvent::ScaleFactorChanged { .. } => {
                let size = overlay.window.inner_size();
                overlay.resize(gpu, self.host.as_ref(), size);
            }
            _ => {}
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Menu(id) => {
                let action = self.tray.as_ref().and_then(|tray| tray.action_for(&id));
                if let Some(action) = action {
                    self.apply_action(event_loop, action);
                    return;
                }
                if let Some(toys) = &mut self.toys {
                    toys.menu_event(&id);
                }
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();

        // Smooth non-blocking toy dragging (keeps snow running at full FPS).
        if self.toys.as_ref().is_some_and(|t| t.is_dragging()) {
            let pos = self.cursor.cursor_pos();
            if let Some(toys) = &mut self.toys {
                toys.follow_cursor(pos);
            }
        }

        // Clear an expired timed pause so the tray checkmark resets and the
        // next click pauses for a full hour again.
        if let Some(until) = self.paused_until {
            if now >= until {
                self.paused_until = None;
                if let Some(tray) = &self.tray {
                    tray.sync(&self.settings, self.paused);
                }
            }
        }

        // Fullscreen detection is polled at 1 Hz, never per frame.
        if now >= self.next_poll {
            let fullscreen = self.detector.fullscreen_active();
            if fullscreen != self.fullscreen {
                self.fullscreen = fullscreen;
                tracing::info!(fullscreen, "fullscreen state changed");
            }
            self.next_poll = now + Duration::from_secs(1);
        }

        // Window snapshot at 10 Hz; the tracker debounces internally.
        if now >= self.next_track {
            self.poll_windows();
            if self.settings.effects.fireflies {
                let pos = self.cursor.cursor_pos();
                for overlay in &mut self.overlays {
                    overlay.set_cursor(pos);
                }
            }
            self.next_track = now + Duration::from_millis(100);
        }

        if self.pause_active() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }

        if now >= self.next_frame {
            for overlay in &self.overlays {
                overlay.window.request_redraw();
            }
            self.next_frame = now + self.frame_interval;
        }

        if self.opts.debug && now >= self.next_log {
            for overlay in &self.overlays {
                tracing::debug!(
                    monitor = %overlay.rect.name,
                    fps = overlay.fps,
                    particles = overlay.particle_count(),
                    windows = self.last_windows.len(),
                    toys = self.toys.as_ref().map(|t| t.len()).unwrap_or(0),
                    "frame stats"
                );
            }
            self.next_log = now + Duration::from_secs(1);
        }

        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}
