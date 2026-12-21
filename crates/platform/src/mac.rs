//! macOS implementations - they arrive in Phase 4.
//!
//! Phase 2 only requires that the workspace compiles and tests on macOS, so the
//! host is a no-op and the detector reports "no fullscreen" until the real
//! implementation lands. This is intentionally explicit, not silently wrong.

use std::sync::Once;

use winit::window::{Window, WindowAttributes};

use crate::{FullscreenDetector, OverlayHost, TrackedWindow, WindowTracker};

pub struct MacOverlayHost;

impl OverlayHost for MacOverlayHost {
    fn configure_window_attributes(&self, attrs: WindowAttributes) -> WindowAttributes {
        attrs
    }

    fn prepare_overlay_window(&self, _window: &Window) {
        static WARNED: Once = Once::new();
        WARNED.call_once(|| {
            tracing::warn!("macOS overlay host is not implemented yet (Phase 4)");
        });
    }

    fn prepare_toy_window(&self, _window: &Window) {
        // Toy window styling arrives with the macOS port (Phase 4).
    }
}

pub struct MacFullscreenDetector;

impl FullscreenDetector for MacFullscreenDetector {
    fn fullscreen_active(&self) -> bool {
        false
    }
}

/// Window tracking on macOS arrives in Phase 4 (`CGWindowListCopyWindowInfo`,
/// bounds/layer/pid only - never titles).
pub struct MacWindowTracker;

impl WindowTracker for MacWindowTracker {
    fn snapshot(&mut self) -> Vec<TrackedWindow> {
        Vec::new()
    }
}
