//! Win32 extended window styles for the overlay.
//!
//! The overlay is PERMANENTLY click-through (AGENTS.md hard rule 4): the
//! styles are applied once at creation and never toggled afterwards.
//!
//! `WS_EX_LAYERED` is required in addition to `WS_EX_TRANSPARENT`: per the
//! layered-window documentation, mouse events are passed to windows below a
//! layered window only when it also has `WS_EX_TRANSPARENT`. The overlay does
//! not use `UpdateLayeredWindow`; the content still comes from the
//! DirectComposition visual.

use winit::window::Window;

#[cfg(target_os = "windows")]
pub fn make_click_through_no_activate(window: &Window) {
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

#[cfg(not(target_os = "windows"))]
pub fn make_click_through_no_activate(_window: &Window) {
    // Other platforms configure click-through via winit attributes in overlay.rs.
}
