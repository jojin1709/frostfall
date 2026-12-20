//! Windows implementations: native overlay styles and fullscreen detection.

use winit::window::Window;

use crate::{FullscreenDetector, OverlayHost};

pub struct WinOverlayHost;

impl OverlayHost for WinOverlayHost {
    fn configure_window_attributes(
        &self,
        attrs: winit::window::WindowAttributes,
    ) -> winit::window::WindowAttributes {
        use winit::platform::windows::WindowAttributesExtWindows;
        attrs
            .with_skip_taskbar(true)
            .with_no_redirection_bitmap(true)
    }

    fn prepare_overlay_window(&self, window: &Window) {
        apply_overlay_styles(window);
    }
}

/// The overlay is PERMANENTLY click-through (AGENTS.md hard rule 4): the
/// styles are applied once and never toggled afterwards.
///
/// `WS_EX_LAYERED` is required in addition to `WS_EX_TRANSPARENT`: per the
/// layered-window documentation, mouse events pass to windows below a layered
/// window only when it also has `WS_EX_TRANSPARENT`. The content still comes
/// from the DirectComposition visual, not from `UpdateLayeredWindow`.
///
/// Must run AFTER winit's last style write (`set_visible`), because winit
/// rewrites `GWL_EXSTYLE` from its own flags on every style update.
pub fn apply_overlay_styles(window: &Window) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);

    // SAFETY: `hwnd` is a live top-level window owned by winit on this thread.
    // GetWindowLongPtrW/SetWindowLongPtrW only read/write the style bits of
    // that window; the handle stays valid for the lifetime of `window`.
    // SetWindowPos only flushes the style change (no move/size/z-order change).
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_style = ex_style
            | (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0)
                as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

pub struct WinFullscreenDetector;

impl FullscreenDetector for WinFullscreenDetector {
    fn fullscreen_active(&self) -> bool {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowRect,
            GetWindowThreadProcessId, IsIconic,
        };

        // SAFETY: read-only queries of the current foreground window and its
        // monitor; all handles come from the OS and no memory outlives its owner.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return false;
            }
            if hwnd == GetDesktopWindow() || hwnd == GetShellWindow() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() {
                return false; // our own windows (tray, overlays)
            }
            if IsIconic(hwnd).as_bool() {
                return false;
            }
            let mut window_rect = RECT::default();
            if GetWindowRect(hwnd, &mut window_rect).is_err() {
                return false;
            }
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return false;
            }
            covers_monitor(window_rect, info.rcMonitor)
        }
    }
}

/// A window is "fullscreen" when it covers its whole monitor (with a small
/// tolerance for borders), which excludes maximized normal windows because
/// they stop at the taskbar.
pub fn covers_monitor(
    window: windows::Win32::Foundation::RECT,
    monitor: windows::Win32::Foundation::RECT,
) -> bool {
    const TOLERANCE: i32 = 2;
    window.left <= monitor.left + TOLERANCE
        && window.top <= monitor.top + TOLERANCE
        && window.right >= monitor.right - TOLERANCE
        && window.bottom >= monitor.bottom - TOLERANCE
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::RECT;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn full_cover_is_fullscreen() {
        assert!(covers_monitor(
            rect(0, 0, 1920, 1080),
            rect(0, 0, 1920, 1080)
        ));
        assert!(covers_monitor(
            rect(-1, -1, 1921, 1081),
            rect(0, 0, 1920, 1080)
        ));
    }

    #[test]
    fn maximized_window_above_taskbar_is_not_fullscreen() {
        // Maximized window stops at the taskbar.
        assert!(!covers_monitor(
            rect(0, 0, 1920, 1040),
            rect(0, 0, 1920, 1080)
        ));
        assert!(!covers_monitor(
            rect(0, 0, 1600, 1080),
            rect(0, 0, 1920, 1080)
        ));
    }

    #[test]
    fn negative_monitor_origin_is_supported() {
        assert!(covers_monitor(
            rect(-1920, -200, 0, 880),
            rect(-1920, -200, 0, 880)
        ));
        assert!(!covers_monitor(
            rect(-1920, -200, 0, 800),
            rect(-1920, -200, 0, 880)
        ));
    }
}
