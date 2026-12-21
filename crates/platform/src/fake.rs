//! Test doubles for every platform trait (AGENTS.md testing rules).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use winit::window::{Window, WindowAttributes};

use crate::{
    CursorProvider, FullscreenDetector, OverlayHost, TrackedWindow, WallpaperSetter, WindowTracker,
};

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

    fn prepare_toy_window(&self, _window: &Window) {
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

/// Window tracker whose snapshot the test controls.
#[derive(Default)]
pub struct FakeWindowTracker {
    windows: Vec<TrackedWindow>,
}

impl FakeWindowTracker {
    pub fn new(windows: Vec<TrackedWindow>) -> Self {
        Self { windows }
    }

    pub fn set(&mut self, windows: Vec<TrackedWindow>) {
        self.windows = windows;
    }
}

impl WindowTracker for FakeWindowTracker {
    fn snapshot(&mut self) -> Vec<TrackedWindow> {
        self.windows.clone()
    }
}

/// Scriptable fake cursor provider.
#[derive(Default)]
pub struct FakeCursorProvider {
    pos: Option<(i32, i32)>,
}

impl FakeCursorProvider {
    pub fn new(pos: Option<(i32, i32)>) -> Self {
        Self { pos }
    }
}

impl CursorProvider for FakeCursorProvider {
    fn cursor_pos(&self) -> Option<(i32, i32)> {
        self.pos
    }
}

/// Records wallpaper paths set during tests.
#[derive(Default)]
pub struct FakeWallpaperSetter {
    last: std::sync::Mutex<Option<std::path::PathBuf>>,
}

impl FakeWallpaperSetter {
    pub fn last_path(&self) -> Option<std::path::PathBuf> {
        self.last.lock().ok().and_then(|g| g.clone())
    }
}

impl WallpaperSetter for FakeWallpaperSetter {
    fn set_wallpaper(&self, path: &std::path::Path) -> Result<(), String> {
        if !path.as_os_str().is_empty() {
            if let Ok(mut g) = self.last.lock() {
                *g = Some(path.to_path_buf());
            }
            Ok(())
        } else {
            Err("wallpaper path is empty".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WindowRect;

    #[test]
    fn fake_tracker_returns_what_it_was_given() {
        let window = TrackedWindow {
            id: 42,
            rect: WindowRect {
                x: -10,
                y: 0,
                width: 100,
                height: 50,
            },
        };
        let mut tracker = FakeWindowTracker::new(vec![window]);
        assert_eq!(tracker.snapshot(), vec![window]);
        tracker.set(Vec::new());
        assert!(tracker.snapshot().is_empty());
    }

    #[test]
    fn fake_detector_is_settable() {
        let detector = FakeFullscreenDetector::default();
        assert!(!detector.fullscreen_active());
        detector.set(true);
        assert!(detector.fullscreen_active());
    }

    #[test]
    fn fake_cursor_and_wallpaper_work() {
        let cursor = FakeCursorProvider::new(Some((120, 240)));
        assert_eq!(cursor.cursor_pos(), Some((120, 240)));
        let wp = FakeWallpaperSetter::default();
        assert!(wp.set_wallpaper(std::path::Path::new("winter.png")).is_ok());
        assert_eq!(wp.last_path(), Some(std::path::PathBuf::from("winter.png")));
        assert!(wp.set_wallpaper(std::path::Path::new("")).is_err());
    }
}
