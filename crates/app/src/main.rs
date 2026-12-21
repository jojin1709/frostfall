//! Frostfall - seasonal desktop overlay.
//!
//! Per-monitor transparent click-through overlays with wgpu (DX12 on Windows,
//! Metal on macOS), 6 weather effects, window-top snow physics, draggable toys
//! and system tray menu.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod debug_draw;
mod debug_text;
mod overlay;
mod screenshot;
mod settings;
mod settings_ui;
mod toy;
mod tray;

use std::process::ExitCode;

const USAGE: &str = "usage: app [--debug] [--screenshot-test] [--fake-monitor] [--paused]

  --debug            draw the debug overlay (FPS, particle count, window size)
  --screenshot-test  render one frame offscreen to screenshot.png and exit
  --fake-monitor     add a synthetic second overlay (single-monitor machines)
  --paused           start with effects paused (idle-CPU measurement)";

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub debug: bool,
    pub screenshot_test: bool,
    pub fake_monitor: bool,
    pub paused: bool,
}

impl Options {
    pub fn parse(args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut opts = Self::default();
        for arg in args {
            match arg.as_str() {
                "--debug" => opts.debug = true,
                "--screenshot-test" => opts.screenshot_test = true,
                "--fake-monitor" => opts.fake_monitor = true,
                "--paused" => opts.paused = true,
                other => return Err(format!("unknown argument: {other}\n\n{USAGE}")),
            }
        }
        Ok(opts)
    }
}

fn init_logging(debug: bool) {
    use tracing_subscriber::filter::Targets;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    // Keep third-party crates quiet even in debug mode; only our own logs
    // follow --debug. Window titles / app names are never logged anywhere.
    let filter = if debug {
        Targets::new()
            .with_default(tracing::Level::WARN)
            .with_target("app", tracing::Level::DEBUG)
    } else {
        Targets::new().with_default(tracing::Level::WARN)
    };
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_target(false)
        .finish()
        .with(filter);
    let _ = subscriber.try_init();
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let opts = match Options::parse(args.into_iter()) {
        Ok(opts) => opts,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    init_logging(opts.debug);

    if opts.screenshot_test {
        return match screenshot::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("screenshot test failed: {err:#}");
                ExitCode::FAILURE
            }
        };
    }

    match app::run(app::AppOptions {
        debug: opts.debug,
        fake_monitor: opts.fake_monitor,
        paused: opts.paused,
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("fatal: {err:#}");
            ExitCode::FAILURE
        }
    }
}
