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
#[cfg(any(target_os = "macos", test))]
mod mac;
#[cfg(target_os = "windows")]
mod win;

pub use fake::{
    FakeCursorProvider, FakeFullscreenDetector, FakeOverlayHost, FakeWallpaperSetter,
    FakeWindowTracker,
};

/// Applies the native styles an overlay window needs (click-through,
/// no-activate, tool window, ...). Idempotent; called after creation and on
/// DPI changes.
pub trait OverlayHost {
    /// Adjust winit window attributes before creation
    /// (e.g. no redirection bitmap on Windows).
    fn configure_window_attributes(&self, attrs: WindowAttributes) -> WindowAttributes;

    fn prepare_overlay_window(&self, window: &Window);

    /// Styles for a clickable toy window: no-activate and tool window, but
    /// NOT click-through (the toy must receive mouse input).
    fn prepare_toy_window(&self, window: &Window);
}

/// Whether a fullscreen app currently covers a monitor (render pause).
pub trait FullscreenDetector {
    fn fullscreen_active(&self) -> bool;
}

/// Screen-space rectangle of a tracked window (physical pixels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// One visible top-level window. The snapshot order is z-order, topmost first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackedWindow {
    pub id: u64,
    pub rect: WindowRect,
}

/// Snapshot provider for visible top-level windows.
///
/// Implementations debounce internally, so calling this often is cheap.
/// Privacy rule: implementations must never read window titles or content.
pub trait WindowTracker {
    fn snapshot(&mut self) -> Vec<TrackedWindow>;
}

/// Polling cursor position provider (NO global hooks).
/// Used only when fireflies are enabled so they gently drift toward a still
/// pointer.
pub trait CursorProvider {
    fn cursor_pos(&self) -> Option<(i32, i32)>;
}

/// Sets the desktop wallpaper to an image file.
pub trait WallpaperSetter {
    fn set_wallpaper(&self, path: &std::path::Path) -> Result<(), String>;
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

/// The real window tracker for this OS.
pub fn window_tracker() -> Box<dyn WindowTracker> {
    #[cfg(target_os = "windows")]
    {
        Box::new(win::WinWindowTracker::new())
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(mac::MacWindowTracker::new())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Box::new(fake::FakeWindowTracker::default())
    }
}

/// The real cursor provider for this OS (polling only, no global hooks).
pub fn cursor_provider() -> Box<dyn CursorProvider> {
    #[cfg(target_os = "windows")]
    {
        Box::new(win::WinCursorProvider)
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(mac::MacCursorProvider)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Box::new(fake::FakeCursorProvider::default())
    }
}

/// The real wallpaper setter for this OS.
pub fn wallpaper_setter() -> Box<dyn WallpaperSetter> {
    #[cfg(target_os = "windows")]
    {
        Box::new(win::WinWallpaperSetter)
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(mac::MacWallpaperSetter)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Box::new(fake::FakeWallpaperSetter::default())
    }
}

/// Whether the OS "Reduce motion" accessibility preference is enabled.
pub fn reduce_motion() -> bool {
    #[cfg(target_os = "windows")]
    {
        win::reduce_motion()
    }
    #[cfg(target_os = "macos")]
    {
        mac::reduce_motion()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        false
    }
}

/// Show a muda context menu over `window` at the cursor (Windows only;
/// no-op elsewhere). Kept in platform so `unsafe` stays out of the app crate.
pub fn show_context_menu(menu: &dyn muda::ContextMenu, window: &Window) {
    #[cfg(target_os = "windows")]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = window.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return;
        };
        // SAFETY: the HWND belongs to a live winit window on this thread, and
        // the menu outlives the call (owned by the caller).
        unsafe {
            menu.show_context_menu_for_hwnd(win32.hwnd.get(), None);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (menu, window);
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
