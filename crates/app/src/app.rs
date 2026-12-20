//! Application shell: winit event loop, per-monitor overlays, tray, and the
//! 30 FPS pacing / render-pause logic.

use std::time::{Duration, Instant};

use tray_icon::TrayIcon;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

use crate::overlay::{self, OverlayWindow};
use crate::renderer::Gpu;
use crate::tray;

/// Events pushed into the winit loop from other threads (tray menu, etc.).
#[derive(Clone, Debug)]
pub enum UserEvent {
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
    overlays: Vec<OverlayWindow>,
    tray: Option<TrayIcon>,
    next_frame: Instant,
    next_log: Instant,
    frame_interval: Duration,
    paused: bool,
}

impl FrostfallApp {
    pub fn new(opts: AppOptions, proxy: EventLoopProxy<UserEvent>) -> Self {
        Self {
            opts,
            proxy,
            gpu: None,
            overlays: Vec::new(),
            tray: None,
            next_frame: Instant::now(),
            next_log: Instant::now(),
            frame_interval: Duration::from_secs_f64(1.0 / 30.0),
            paused: opts.paused,
        }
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
            self.overlays
                .push(OverlayWindow::new(event_loop, &gpu, rect)?);
        }
        self.tray = Some(tray::create(self.proxy.clone())?);
        self.gpu = Some(gpu);
        Ok(())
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
        _event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(gpu) = &self.gpu else {
            return;
        };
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
            WindowEvent::Resized(size) => overlay.resize(gpu, size),
            WindowEvent::ScaleFactorChanged { .. } => {
                let size = overlay.window.inner_size();
                overlay.resize(gpu, size);
            }
            _ => {}
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Quit => {
                tracing::info!("quit requested from tray");
                event_loop.exit();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if self.paused {
            // Render pause: no redraws, no wakeups. The tray proxy still wakes
            // the loop for Quit.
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
