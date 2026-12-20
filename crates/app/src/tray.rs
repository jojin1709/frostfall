//! System tray icon + menu. The tray is the primary UI (AGENTS.md);
//! Phase 1 only ships Quit.

use std::sync::Arc;

use muda::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use winit::event_loop::EventLoopProxy;

use crate::app::UserEvent;

/// 32x32 RGBA app icon (the Frostfall snowman), generated from the master art.
const ICON_RGBA: &[u8] = include_bytes!("../assets/tray-icon-32.rgba");
const ICON_SIZE: u32 = 32;

/// Create the tray icon and Quit menu item. The returned `TrayIcon` must be
/// kept alive for the tray to stay visible.
pub fn create(proxy: EventLoopProxy<UserEvent>) -> anyhow::Result<TrayIcon> {
    let menu = Menu::new();
    let quit = MenuItem::new("Quit Frostfall", true, None);
    menu.append(&quit)?;
    let quit_id = quit.id().clone();

    let icon = Icon::from_rgba(ICON_RGBA.to_vec(), ICON_SIZE, ICON_SIZE)?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_icon(icon)
        .with_tooltip("Frostfall")
        .build()?;

    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if event.id == quit_id {
            let _ = proxy.send_event(UserEvent::Quit);
        }
    })));

    Ok(tray)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_is_rgba_and_non_empty() {
        assert_eq!(ICON_RGBA.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        assert!(ICON_RGBA.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
    }
}
