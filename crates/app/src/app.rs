//! Application shell: winit event loop, per-monitor overlays, tray menu,
//! settings, pause states and the frame pacing / render-pause logic.

use std::time::{Duration, Instant};

use platform::{FullscreenDetector, OverlayHost};
use render::Gpu;
use sim::{Intensity, Weather};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

use crate::overlay::{self, OverlayWindow};
use crate::settings::{IntensitySetting, Settings};
use crate::tray::TrayMenu;

/// Actions triggered from the tray menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    ToggleEffect(Weather),
    SetIntensity(Intensity),
    SetFpsCap(u32),
    TogglePause,
    Quit,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AppOptions {
    pub debug: bool,
    pub fake_monitor: bool,
    /// Start with effects paused (used to measure idle CPU).
    pub paused: bool,
}

pub fn run(opts: AppOptions) -> anyhow::Result<()> {
    let event_loop = EventLoop::<TrayAction>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let mut app = FrostfallApp::new(opts, proxy);
    event_loop.run_app(&mut app)?;
    Ok(())
}

pub struct FrostfallApp {
    opts: AppOptions,
    proxy: EventLoopProxy<TrayAction>,
    gpu: Option<Gpu>,
    host: Box<dyn OverlayHost>,
    detector: Box<dyn FullscreenDetector>,
    overlays: Vec<OverlayWindow>,
    tray: Option<TrayMenu>,
    settings: Settings,
    /// `--paused`: dev flag for idle-CPU measurement.
    paused: bool,
    /// Timed pause ("Pause 1 hour").
    paused_until: Option<Instant>,
    fullscreen: bool,
    next_frame: Instant,
    next_log: Instant,
    next_poll: Instant,
    frame_interval: Duration,
}

impl FrostfallApp {
    pub fn new(opts: AppOptions, proxy: EventLoopProxy<TrayAction>) -> Self {
        let settings = Settings::load();
        Self {
            opts,
            proxy,
            gpu: None,
            host: platform::overlay_host(),
            detector: platform::fullscreen_detector(),
            overlays: Vec::new(),
            tray: None,
            frame_interval: Duration::from_secs_f64(1.0 / settings.fps_cap as f64),
            settings,
            paused: opts.paused,
            paused_until: None,
            fullscreen: false,
            next_frame: Instant::now(),
            next_log: Instant::now(),
            next_poll: Instant::now(),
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
        self.tray = Some(TrayMenu::new(self.proxy.clone(), &self.settings)?);
        self.gpu = Some(gpu);
        Ok(())
    }

    fn apply_action(&mut self, event_loop: &ActiveEventLoop, action: TrayAction) {
        match action {
            TrayAction::ToggleEffect(weather) => {
                let enabled = !self.settings.effects.enabled(weather);
                self.settings.effects.set(weather, enabled);
                for overlay in &mut self.overlays {
                    overlay.set_effect(weather, enabled);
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
        if let Err(err) = self.settings.save() {
            tracing::warn!("could not save settings: {err:#}");
        }
        self.next_frame = Instant::now();
        for overlay in &self.overlays {
            overlay.window.request_redraw();
        }
    }
}

impl ApplicationHandler<TrayAction> for FrostfallApp {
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
        _event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(gpu) = &self.gpu else {
            return;
        };
        let Some(overlay) = self
            .overlays
            .iter_mut()
            .find(|o| o.window.id() == window_id)
        else {
            return;
        };
        match event {
            WindowEvent::RedrawRequested => {
                if let Err(err) = overlay.render(gpu) {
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

    fn user_event(&mut self, event_loop: &ActiveEventLoop, action: TrayAction) {
        self.apply_action(event_loop, action);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();

        // Fullscreen detection is polled at 1 Hz, never per frame.
        if now >= self.next_poll {
            let fullscreen = self.detector.fullscreen_active();
            if fullscreen != self.fullscreen {
                self.fullscreen = fullscreen;
                tracing::info!(fullscreen, "fullscreen state changed");
            }
            self.next_poll = now + Duration::from_secs(1);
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
                    "frame stats"
                );
            }
            self.next_log = now + Duration::from_secs(1);
        }

        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}
