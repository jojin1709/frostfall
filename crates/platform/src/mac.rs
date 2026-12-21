//! macOS platform layer (Phase 4).
//!
//! Uses `objc2` for NSWindow overlay attributes and `CGWindowListCopyWindowInfo`
//! for privacy-safe window tracking.
//!
//! Privacy invariant (AGENTS.md hard rule 6 & 9):
//! - NEVER read `kCGWindowName` or `kCGWindowOwnerName` (avoids the macOS
//!   Screen Recording permission prompt).
//! - Read ONLY window number, bounds, layer, and owner PID.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::time::{Duration, Instant};

use winit::window::{Window, WindowAttributes};

use crate::{
    CursorProvider, FullscreenDetector, OverlayHost, TrackedWindow, WallpaperSetter, WindowRect,
    WindowTracker,
};

/// Window layer of normal application windows on macOS.
pub const LAYER_NORMAL: i64 = 0;
/// Window layer of the macOS Dock (included as a snow-catching top edge).
pub const LAYER_DOCK: i64 = 20;

/// Raw metadata extracted from `CGWindowListCopyWindowInfo`.
/// Contains NO window titles or app names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacRawWindow {
    pub id: u64,
    pub owner_pid: i64,
    pub layer: i64,
    pub rect: WindowRect,
}

/// Pure selection over macOS window snapshots: keeps normal app windows
/// (`layer == 0`) and the Dock (`layer == 20`), skips our own process and
/// empty rects, and preserves front-to-back z-order.
pub fn select_mac_windows(candidates: &[MacRawWindow], own_pid: i64) -> Vec<TrackedWindow> {
    candidates
        .iter()
        .filter(|w| {
            (w.layer == LAYER_NORMAL || w.layer == LAYER_DOCK)
                && w.owner_pid != own_pid
                && w.rect.width > 0
                && w.rect.height > 0
        })
        .map(|w| TrackedWindow {
            id: w.id,
            rect: w.rect,
        })
        .collect()
}

/// Whether a window rect covers an entire display (tolerance for rounding).
pub fn covers_display(window: WindowRect, display: WindowRect) -> bool {
    const TOLERANCE: i32 = 2;
    let w_right = window.x.saturating_add(window.width as i32);
    let w_bottom = window.y.saturating_add(window.height as i32);
    let d_right = display.x.saturating_add(display.width as i32);
    let d_bottom = display.y.saturating_add(display.height as i32);
    window.x <= display.x + TOLERANCE
        && window.y <= display.y + TOLERANCE
        && w_right >= d_right - TOLERANCE
        && w_bottom >= d_bottom - TOLERANCE
}

/// NSWindow collection behavior flags used for desktop overlays and toys.
/// Matches AppKit's `NSWindowCollectionBehavior` bitmask.
const NS_COLLECTION_CAN_JOIN_ALL_SPACES: usize = 1 << 0;
const NS_COLLECTION_STATIONARY: usize = 1 << 4;
const NS_COLLECTION_IGNORES_CYCLE: usize = 1 << 6;
const NS_COLLECTION_FULL_SCREEN_AUXILIARY: usize = 1 << 8;

/// High window level above normal apps and menus, without blocking system UI.
const NS_STATUS_WINDOW_LEVEL: isize = 25;

pub struct MacOverlayHost;

impl OverlayHost for MacOverlayHost {
    fn configure_window_attributes(&self, attrs: WindowAttributes) -> WindowAttributes {
        attrs.with_transparent(true).with_decorations(false)
    }

    fn prepare_overlay_window(&self, window: &Window) {
        #[cfg(target_os = "macos")]
        apply_ns_window_style(window, true);
        #[cfg(not(target_os = "macos"))]
        let _ = window;
    }

    fn prepare_toy_window(&self, window: &Window) {
        #[cfg(target_os = "macos")]
        apply_ns_window_style(window, false);
        #[cfg(not(target_os = "macos"))]
        let _ = window;
    }
}

#[cfg(target_os = "macos")]
fn apply_ns_window_style(window: &Window, click_through: bool) {
    use objc2::msg_send;
    use objc2::runtime::{AnyObject, Bool};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return;
    };
    let ns_view = appkit.ns_view.as_ptr().cast::<AnyObject>();
    if ns_view.is_null() {
        return;
    }

    let behavior = NS_COLLECTION_CAN_JOIN_ALL_SPACES
        | NS_COLLECTION_STATIONARY
        | NS_COLLECTION_IGNORES_CYCLE
        | NS_COLLECTION_FULL_SCREEN_AUXILIARY;

    // SAFETY: `ns_view` comes from a live winit window on the main thread.
    // All selectors are standard AppKit `NSView` / `NSWindow` setters and
    // accept primitive scalars (`Bool`, `isize`, `usize`).
    unsafe {
        let ns_window: *mut AnyObject = msg_send![ns_view, window];
        if ns_window.is_null() {
            return;
        }
        let _: () = msg_send![ns_window, setOpaque: Bool::NO];
        let _: () = msg_send![ns_window, setHasShadow: Bool::NO];
        let _: () = msg_send![ns_window, setIgnoresMouseEvents: Bool::new(click_through)];
        let _: () = msg_send![ns_window, setLevel: NS_STATUS_WINDOW_LEVEL];
        let _: () = msg_send![ns_window, setCollectionBehavior: behavior];
    }
}

pub struct MacFullscreenDetector;

impl FullscreenDetector for MacFullscreenDetector {
    fn fullscreen_active(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            let own_pid = std::process::id() as i64;
            let displays = display_bounds_logical();
            if displays.is_empty() {
                return false;
            }
            let windows = query_cg_windows();
            windows.iter().any(|w| {
                w.layer == LAYER_NORMAL
                    && w.owner_pid != own_pid
                    && displays.iter().any(|&d| covers_display(w.rect, d))
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            false
        }
    }
}

/// Debounced macOS window tracker (~20 Hz = 50 ms) using
/// `CGWindowListCopyWindowInfo`. Never reads window titles.
pub struct MacWindowTracker {
    cache: Vec<TrackedWindow>,
    last_run: Option<Instant>,
}

impl MacWindowTracker {
    pub fn new() -> Self {
        Self {
            cache: Vec::new(),
            last_run: None,
        }
    }
}

impl Default for MacWindowTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowTracker for MacWindowTracker {
    fn snapshot(&mut self) -> Vec<TrackedWindow> {
        const DEBOUNCE: Duration = Duration::from_millis(50); // 20 Hz
        let now = Instant::now();
        if let Some(last) = self.last_run {
            if now.duration_since(last) < DEBOUNCE {
                return self.cache.clone();
            }
        }
        self.last_run = Some(now);
        #[cfg(target_os = "macos")]
        {
            let own_pid = std::process::id() as i64;
            let scale = main_display_scale();
            let raw: Vec<MacRawWindow> = query_cg_windows()
                .into_iter()
                .map(|mut w| {
                    w.rect = scale_rect(w.rect, scale);
                    w
                })
                .collect();
            self.cache = select_mac_windows(&raw, own_pid);
        }
        self.cache.clone()
    }
}

/// Convert logical Quartz points to physical pixels for Retina displays.
pub fn scale_rect(rect: WindowRect, scale: f64) -> WindowRect {
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    WindowRect {
        x: (rect.x as f64 * s).round() as i32,
        y: (rect.y as f64 * s).round() as i32,
        width: (rect.width as f64 * s).round().max(0.0) as u32,
        height: (rect.height as f64 * s).round().max(0.0) as u32,
    }
}

/// Cursor position provider on macOS (stub returns `None` until NSEvent query
/// is wired; never installs global event taps).
pub struct MacCursorProvider;

impl CursorProvider for MacCursorProvider {
    fn cursor_pos(&self) -> Option<(i32, i32)> {
        None
    }
}

/// Sets the macOS desktop picture via `osascript` Finder AppleScript.
pub struct MacWallpaperSetter;

impl WallpaperSetter for MacWallpaperSetter {
    fn set_wallpaper(&self, path: &std::path::Path) -> Result<(), String> {
        if !path.is_file() {
            return Err(format!("wallpaper file does not exist: {}", path.display()));
        }
        let escaped = path.to_string_lossy().replace('"', "\\\"");
        let script = format!(
            "tell application \"Finder\" to set desktop picture to POSIX file \"{escaped}\""
        );
        let status = std::process::Command::new("osascript")
            .args(["-e", &script])
            .status()
            .map_err(|e| format!("failed to run osascript: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("osascript returned non-zero status".to_string())
        }
    }
}

/// macOS "Reduce motion" check (defaults to `false` until wired to
/// `NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion`).
pub fn reduce_motion() -> bool {
    false
}

#[cfg(target_os = "macos")]
fn main_display_scale() -> f64 {
    use core_graphics::display::CGDisplay;
    let display = CGDisplay::main();
    let mode = match display.display_mode() {
        Some(m) => m,
        None => return 1.0,
    };
    let logical_w = display.pixels_wide() as f64;
    let backing_w = mode.pixel_width() as f64;
    if logical_w > 0.0 && backing_w > 0.0 {
        backing_w / logical_w
    } else {
        1.0
    }
}

#[cfg(target_os = "macos")]
fn display_bounds_logical() -> Vec<WindowRect> {
    use core_graphics::display::CGDisplay;
    let Ok(ids) = CGDisplay::active_displays() else {
        return Vec::new();
    };
    ids.into_iter()
        .map(|id| {
            let b = CGDisplay::new(id).bounds();
            WindowRect {
                x: b.origin.x.round() as i32,
                y: b.origin.y.round() as i32,
                width: b.size.width.max(0.0).round() as u32,
                height: b.size.height.max(0.0).round() as u32,
            }
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn query_cg_windows() -> Vec<MacRawWindow> {
    use core_foundation::array::CFArray;
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::dictionary::CFDictionary;
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;
    use core_graphics::display::{
        kCGNullWindowID, kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly,
        CGWindowListCopyWindowInfo,
    };

    let options = kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements;
    // SAFETY: CoreGraphics returns a newly retained CFArray (or null) of
    // CFDictionary entries describing on-screen windows.
    let ptr = unsafe { CGWindowListCopyWindowInfo(options, kCGNullWindowID) };
    if ptr.is_null() {
        return Vec::new();
    }
    // SAFETY: `ptr` follows the Create Rule (owned by us), so wrap under
    // Create rule to release cleanly on drop.
    let array: CFArray<CFDictionary<CFString, CFType>> =
        unsafe { CFArray::wrap_under_create_rule(ptr.cast()) };

    // Only read id, owner PID, layer, and bounds. NEVER kCGWindowName.
    let key_number = CFString::from_static_string("kCGWindowNumber");
    let key_pid = CFString::from_static_string("kCGWindowOwnerPID");
    let key_layer = CFString::from_static_string("kCGWindowLayer");
    let key_bounds = CFString::from_static_string("kCGWindowBounds");
    let key_x = CFString::from_static_string("X");
    let key_y = CFString::from_static_string("Y");
    let key_w = CFString::from_static_string("Width");
    let key_h = CFString::from_static_string("Height");

    let get_i64 = |dict: &CFDictionary<CFString, CFType>, key: &CFString| -> Option<i64> {
        let val = dict.find(key)?;
        val.downcast::<CFNumber>().and_then(|n| n.to_i64())
    };
    let get_f64 = |dict: &CFDictionary<CFString, CFType>, key: &CFString| -> Option<f64> {
        let val = dict.find(key)?;
        val.downcast::<CFNumber>().and_then(|n| n.to_f64())
    };

    let mut out = Vec::with_capacity(array.len() as usize);
    for entry in array.iter() {
        let Some(id) = get_i64(&entry, &key_number) else {
            continue;
        };
        let Some(owner_pid) = get_i64(&entry, &key_pid) else {
            continue;
        };
        let Some(layer) = get_i64(&entry, &key_layer) else {
            continue;
        };
        let Some(bounds_val) = entry.find(&key_bounds) else {
            continue;
        };
        let Some(bounds) = bounds_val.downcast::<CFDictionary>() else {
            continue;
        };
        // SAFETY: `kCGWindowBounds` dictionary keys are CFString and values
        // are CFNumber; we cast into the typed wrapper for lookup.
        let bounds: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule(bounds.as_concrete_TypeRef().cast()) };
        let x = get_f64(&bounds, &key_x).unwrap_or(0.0).round() as i32;
        let y = get_f64(&bounds, &key_y).unwrap_or(0.0).round() as i32;
        let width = get_f64(&bounds, &key_w).unwrap_or(0.0).max(0.0).round() as u32;
        let height = get_f64(&bounds, &key_h).unwrap_or(0.0).max(0.0).round() as u32;
        out.push(MacRawWindow {
            id: id as u64,
            owner_pid,
            layer,
            rect: WindowRect {
                x,
                y,
                width,
                height,
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(id: u64, pid: i64, layer: i64, width: u32, height: u32) -> MacRawWindow {
        MacRawWindow {
            id,
            owner_pid: pid,
            layer,
            rect: WindowRect {
                x: 10,
                y: 20,
                width,
                height,
            },
        }
    }

    #[test]
    fn select_mac_windows_keeps_normal_and_dock_and_preserves_order() {
        let own = 42;
        let input = vec![
            raw(1, own, LAYER_NORMAL, 200, 100), // own process skipped
            raw(2, 100, LAYER_NORMAL, 500, 300), // normal window kept
            raw(3, 101, -1, 500, 300),           // desktop element skipped
            raw(4, 102, 25, 500, 24),            // menu bar / status skipped
            raw(5, 103, LAYER_DOCK, 1440, 70),   // Dock kept
            raw(6, 104, LAYER_NORMAL, 0, 100),   // empty rect skipped
            raw(7, 105, LAYER_NORMAL, 300, 200), // normal window kept
        ];
        let out = select_mac_windows(&input, own);
        assert_eq!(out.iter().map(|w| w.id).collect::<Vec<_>>(), vec![2, 5, 7]);
    }

    #[test]
    fn covers_display_detects_fullscreen_and_excludes_docked() {
        let display = WindowRect {
            x: 0,
            y: 0,
            width: 1440,
            height: 900,
        };
        assert!(covers_display(display, display));
        assert!(covers_display(
            WindowRect {
                x: -1,
                y: -1,
                width: 1442,
                height: 902,
            },
            display
        ));
        // Window leaving room for menu bar / Dock is not fullscreen.
        assert!(!covers_display(
            WindowRect {
                x: 0,
                y: 25,
                width: 1440,
                height: 800,
            },
            display
        ));
    }

    #[test]
    fn scale_rect_handles_retina_and_invalid_scale() {
        let logical = WindowRect {
            x: 100,
            y: 50,
            width: 400,
            height: 300,
        };
        assert_eq!(
            scale_rect(logical, 2.0),
            WindowRect {
                x: 200,
                y: 100,
                width: 800,
                height: 600,
            }
        );
        assert_eq!(scale_rect(logical, 0.0), logical);
    }
}
