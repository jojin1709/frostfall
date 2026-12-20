//! Test doubles for every platform trait (AGENTS.md testing rules).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use winit::window::{Window, WindowAttributes};

use crate::{FullscreenDetector, OverlayHost};

/// Counts how often the overlay window was prepared.
#[derive(Default)]
pub struct FakeOverlayHost {
    prepared: AtomicUsize,
}

impl FakeOverlayHost {
    pub fn prepared_count(&self) -> usize {
        self.prepared.load(Ordering::Relaxed)
    }
}

impl OverlayHost for FakeOverlayHost {
    fn configure_window_attributes(&self, attrs: WindowAttributes) -> WindowAttributes {
        attrs
    }

    fn prepare_overlay_window(&self, _window: &Window) {
        self.prepared.fetch_add(1, Ordering::Relaxed);
    }
}

/// Fullscreen state controlled by the test.
#[derive(Default)]
pub struct FakeFullscreenDetector {
    fullscreen: AtomicBool,
}

impl FakeFullscreenDetector {
    pub fn new(fullscreen: bool) -> Self {
        Self {
            fullscreen: AtomicBool::new(fullscreen),
        }
    }

    pub fn set(&self, fullscreen: bool) {
        self.fullscreen.store(fullscreen, Ordering::Relaxed);
    }
}

impl FullscreenDetector for FakeFullscreenDetector {
    fn fullscreen_active(&self) -> bool {
        self.fullscreen.load(Ordering::Relaxed)
    }
}
