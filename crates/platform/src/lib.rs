//! Frostfall platform layer: the only crate allowed to contain `cfg`-gated
//! OS code.
//!
//! Phase 2 exposes what the app actually uses: [`OverlayHost`] (native window
//! styles) and [`FullscreenDetector`] (render pause). `WindowTracker` and
//! `WallpaperSetter` arrive with the phases that need them (3 and 5), not as
//! empty stubs.

use std::path::PathBuf;

use winit::window::{Window, WindowAttributes};

mod fake;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "windows")]
mod win;

pub use fake::{FakeFullscreenDetector, FakeOverlayHost};

/// Applies the native styles an overlay window needs (click-through,
/// no-activate, tool window, ...). Idempotent; called after creation and on
/// DPI changes.
pub trait OverlayHost {
    /// Adjust winit window attributes before creation
    /// (e.g. no redirection bitmap on Windows).
    fn configure_window_attributes(&self, attrs: WindowAttributes) -> WindowAttributes;

    fn prepare_overlay_window(&self, window: &Window);
}

/// Whether a fullscreen app currently covers a monitor (render pause).
pub trait FullscreenDetector {
    fn fullscreen_active(&self) -> bool;
}

/// The real overlay host for this OS.
pub fn overlay_host() -> Box<dyn OverlayHost> {
    #[cfg(target_os = "windows")]
    {
        Box::new(win::WinOverlayHost)
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(mac::MacOverlayHost)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Box::new(fake::FakeOverlayHost::default())
    }
}

/// The real fullscreen detector for this OS.
pub fn fullscreen_detector() -> Box<dyn FullscreenDetector> {
    #[cfg(target_os = "windows")]
    {
        Box::new(win::WinFullscreenDetector)
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(mac::MacFullscreenDetector)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Box::new(fake::FakeFullscreenDetector::default())
    }
}

/// Per-user configuration directory for Frostfall.
pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("Frostfall");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Frostfall");
        }
    }
    std::env::temp_dir().join("Frostfall")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_dir_is_absolute_and_named() {
        let dir = config_dir();
        assert!(dir.is_absolute(), "config dir should be absolute: {dir:?}");
        assert!(dir.ends_with("Frostfall"), "unexpected config dir: {dir:?}");
    }

    #[test]
    fn factories_return_working_objects() {
        // These touch only cheap state, no window is created.
        let detector = fullscreen_detector();
        let _ = detector.fullscreen_active();
        let _ = overlay_host();
    }
}
