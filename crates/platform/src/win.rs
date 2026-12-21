//! Windows implementations: native overlay styles, fullscreen detection and
//! window tracking.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use winit::window::Window;

use crate::{
    CursorProvider, FullscreenDetector, OverlayHost, TrackedWindow, WallpaperSetter, WindowRect,
    WindowTracker,
};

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

    fn prepare_toy_window(&self, window: &Window) {
        apply_toy_styles(window);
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

/// Toy windows are clickable: no-activate + tool window, but NOT
/// click-through. Same rule as the overlay styles: apply after winit's last
/// style write.
pub fn apply_toy_styles(window: &Window) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
    // SAFETY: live window owned by winit on this thread; only its style bits
    // are read and written. SetWindowPos only flushes the style change.
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_style = ex_style | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize;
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

// ---------------------------------------------------------------------------
// Window tracker
// ---------------------------------------------------------------------------

/// Set by the WinEvent hook callback whenever the window layout may have
/// changed; `snapshot` clears it.
static TRACKER_DIRTY: AtomicBool = AtomicBool::new(true);

fn raw_candidates() -> &'static Mutex<Vec<RawWindow>> {
    static CANDIDATES: OnceLock<Mutex<Vec<RawWindow>>> = OnceLock::new();
    CANDIDATES.get_or_init(|| Mutex::new(Vec::new()))
}

/// Raw candidate collected by the `EnumWindows` callback (which cannot
/// capture state), consumed synchronously right after enumeration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawWindow {
    pub hwnd: isize,
    pub pid: u32,
    pub rect: WindowRect,
    pub visible: bool,
    pub iconic: bool,
    pub tool_window: bool,
    pub cloaked: bool,
}

/// Pure selection: apply the visibility rules and keep z-order
/// (`EnumWindows` order is topmost first).
pub fn select_windows(candidates: &[RawWindow], own_pid: u32) -> Vec<TrackedWindow> {
    candidates
        .iter()
        .filter(|w| {
            w.visible
                && !w.iconic
                && !w.tool_window
                && !w.cloaked
                && w.pid != own_pid
                && w.rect.width > 0
                && w.rect.height > 0
        })
        .map(|w| TrackedWindow {
            id: w.hwnd as u64,
            rect: w.rect,
        })
        .collect()
}

/// Event-hook driven tracker. The hook only flips a dirty flag; the actual
/// enumeration is debounced and happens inside `snapshot`.
pub struct WinWindowTracker {
    hooks: Vec<windows::Win32::UI::Accessibility::HWINEVENTHOOK>,
    cache: Vec<TrackedWindow>,
    last_run: Option<Instant>,
}

impl WinWindowTracker {
    pub fn new() -> Self {
        use windows::Win32::UI::Accessibility::SetWinEventHook;
        use windows::Win32::UI::WindowsAndMessaging::{
            EVENT_OBJECT_DESTROY, EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND,
            WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
        };

        let mut hooks = Vec::new();
        // SAFETY: hooks are out-of-context (callback runs on our message
        // loop), process-wide, and stored so they can be unhooked on drop.
        // The callback only stores an atomic bool.
        unsafe {
            for (min, max) in [
                (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
                (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
                (EVENT_OBJECT_DESTROY, EVENT_OBJECT_DESTROY),
            ] {
                let hook = SetWinEventHook(
                    min,
                    max,
                    None,
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                );
                if !hook.is_invalid() {
                    hooks.push(hook);
                }
            }
        }
        TRACKER_DIRTY.store(true, Ordering::Relaxed);
        Self {
            hooks,
            cache: Vec::new(),
            last_run: None,
        }
    }
}

impl Default for WinWindowTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for WinWindowTracker {
    fn drop(&mut self) {
        use windows::Win32::UI::Accessibility::UnhookWinEvent;
        for &hook in &self.hooks {
            // SAFETY: every handle was returned by SetWinEventHook in `new`.
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
    }
}

impl WindowTracker for WinWindowTracker {
    fn snapshot(&mut self) -> Vec<TrackedWindow> {
        const DEBOUNCE: Duration = Duration::from_millis(100);
        let now = Instant::now();
        if let Some(last) = self.last_run {
            if now.duration_since(last) < DEBOUNCE {
                return self.cache.clone();
            }
            if !TRACKER_DIRTY.swap(false, Ordering::Relaxed) {
                return self.cache.clone();
            }
        } else {
            TRACKER_DIRTY.store(false, Ordering::Relaxed);
        }
        self.last_run = Some(now);
        self.cache = enumerate_windows();
        self.cache.clone()
    }
}

/// SAFETY: WinEvent callbacks are invoked by the OS; this one touches only an
/// atomic and ignores all handles it receives.
unsafe extern "system" fn win_event_proc(
    _hook: windows::Win32::UI::Accessibility::HWINEVENTHOOK,
    _event: u32,
    hwnd: windows::Win32::Foundation::HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    // OBJID_WINDOW == 0, CHILDID_SELF == 0: only whole-window events.
    if hwnd.0.is_null() || id_object != 0 || id_child != 0 {
        return;
    }
    TRACKER_DIRTY.store(true, Ordering::Relaxed);
}

fn enumerate_windows() -> Vec<TrackedWindow> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, GWL_EXSTYLE, WS_EX_TOOLWINDOW,
    };

    unsafe extern "system" fn enum_proc(hwnd: HWND, _lparam: LPARAM) -> BOOL {
        let Ok(mut buf) = raw_candidates().lock() else {
            return BOOL(1);
        };
        let mut pid = 0u32;
        // SAFETY: hwnd is provided by EnumWindows and only read.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        // SAFETY: read-only queries on a live window handle.
        let (visible, iconic, ex_style) = unsafe {
            (
                IsWindowVisible(hwnd).as_bool(),
                IsIconic(hwnd).as_bool(),
                GetWindowLongPtrW(hwnd, GWL_EXSTYLE),
            )
        };
        let tool_window = ex_style & (WS_EX_TOOLWINDOW.0 as isize) != 0;

        let mut cloaked = 0u32;
        // SAFETY: writes at most 4 bytes into `cloaked`.
        let cloaked = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                (&mut cloaked as *mut u32).cast(),
                std::mem::size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
        };

        let mut extended = RECT::default();
        // SAFETY: writes at most one RECT into `extended`.
        let rect = if unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&mut extended as *mut RECT).cast(),
                std::mem::size_of::<RECT>() as u32,
            )
        }
        .is_ok()
        {
            rect_from_dwm(extended)
        } else {
            let mut fallback = RECT::default();
            // SAFETY: writes at most one RECT into `fallback`.
            if unsafe { GetWindowRect(hwnd, &mut fallback) }.is_ok() {
                rect_from_dwm(fallback)
            } else {
                WindowRect {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                }
            }
        };

        buf.push(RawWindow {
            hwnd: hwnd.0 as isize,
            pid,
            rect,
            visible,
            iconic,
            tool_window,
            cloaked,
        });
        BOOL(1)
    }

    if let Ok(mut buf) = raw_candidates().lock() {
        buf.clear();
    }
    // SAFETY: enum_proc only reads window metadata and appends to the
    // thread-owned candidate buffer; EnumWindows runs it synchronously.
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(0));
    }
    let candidates = raw_candidates()
        .lock()
        .map(|buf| buf.clone())
        .unwrap_or_default();
    select_windows(&candidates, std::process::id())
}

fn rect_from_dwm(rect: windows::Win32::Foundation::RECT) -> WindowRect {
    WindowRect {
        x: rect.left,
        y: rect.top,
        width: (rect.right - rect.left).max(0) as u32,
        height: (rect.bottom - rect.top).max(0) as u32,
    }
}

// ---------------------------------------------------------------------------
// Cursor provider, wallpaper setter & reduce-motion
// ---------------------------------------------------------------------------

pub struct WinCursorProvider;

impl CursorProvider for WinCursorProvider {
    fn cursor_pos(&self) -> Option<(i32, i32)> {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut pt = POINT::default();
        // SAFETY: `pt` is a valid stack-allocated POINT written by GetCursorPos.
        unsafe { GetCursorPos(&mut pt).ok().map(|()| (pt.x, pt.y)) }
    }
}

pub struct WinWallpaperSetter;

impl WallpaperSetter for WinWallpaperSetter {
    fn set_wallpaper(&self, path: &std::path::Path) -> Result<(), String> {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::UI::WindowsAndMessaging::{
            SystemParametersInfoW, SPIF_SENDWININICHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
        };
        if !path.is_file() {
            return Err(format!("wallpaper file does not exist: {}", path.display()));
        }
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `wide` is a valid NUL-terminated UTF-16 string that lives
        // for the entire SystemParametersInfoW call.
        unsafe {
            SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(wide.as_ptr().cast_mut().cast()),
                SPIF_UPDATEINIFILE | SPIF_SENDWININICHANGE,
            )
            .map_err(|e| format!("failed to set wallpaper: {e}"))
        }
    }
}

/// Reads Windows "Animation effects" preference (`SPI_GETCLIENTAREAANIMATION`).
pub fn reduce_motion() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };
    let mut enabled: i32 = 1;
    // SAFETY: writes one 4-byte BOOL into `enabled`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut enabled as *mut i32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    ok && enabled == 0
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

    #[allow(clippy::too_many_arguments)]
    fn raw(
        hwnd: isize,
        pid: u32,
        width: u32,
        height: u32,
        visible: bool,
        iconic: bool,
        tool_window: bool,
        cloaked: bool,
    ) -> RawWindow {
        RawWindow {
            hwnd,
            pid,
            rect: WindowRect {
                x: 0,
                y: 0,
                width,
                height,
            },
            visible,
            iconic,
            tool_window,
            cloaked,
        }
    }

    #[test]
    fn select_windows_filters_and_keeps_z_order() {
        let own = std::process::id();
        let candidates = vec![
            raw(1, own, 100, 100, true, false, false, false), // own process
            raw(2, 7, 100, 100, true, false, false, false),   // ok
            raw(3, 7, 100, 100, false, false, false, false),  // invisible
            raw(4, 7, 100, 100, true, true, false, false),    // minimized
            raw(5, 7, 100, 100, true, false, true, false),    // tool window
            raw(6, 7, 100, 100, true, false, false, true),    // cloaked
            raw(7, 7, 0, 0, true, false, false, false),       // empty rect
            raw(8, 7, 100, 100, true, false, false, false),   // ok
        ];
        let selected = select_windows(&candidates, own);
        assert_eq!(
            selected.iter().map(|w| w.id).collect::<Vec<_>>(),
            vec![2, 8]
        );
        assert_eq!(selected[0].rect.width, 100);
    }

    #[test]
    fn select_windows_empty_input() {
        assert!(select_windows(&[], 1).is_empty());
    }
}
