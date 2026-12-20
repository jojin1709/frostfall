//! System tray icon + menu. The tray is the primary UI (AGENTS.md);
//! Phase 1 only ships Quit.

use std::sync::Arc;

use muda::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use winit::event_loop::EventLoopProxy;

use crate::app::UserEvent;

/// 32x32 procedurally drawn snowflake icon (white, 6-fold symmetric).
fn icon_rgba() -> Vec<u8> {
    const SIZE: u32 = 32;
    let center = SIZE as f32 / 2.0;
    let r_max = center - 1.0;
    let sector = std::f32::consts::PI / 3.0;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 + 0.5 - center;
            let dy = y as f32 + 0.5 - center;
            let r = (dx * dx + dy * dy).sqrt();
            if r > r_max {
                continue;
            }
            let angle = dy.atan2(dx);
            let folded = (angle.rem_euclid(sector) - sector / 2.0).abs();
            let dist = r * folded.sin();
            let width = 1.4 * (1.0 - 0.5 * r / r_max);
            let mut alpha = (1.0 - dist / width).clamp(0.0, 1.0);
            alpha *= ((r_max - r) / 2.0).clamp(0.0, 1.0);
            if r < 2.0 {
                alpha = alpha.max(0.9);
            }
            if alpha > 0.0 {
                let idx = ((y * SIZE + x) * 4) as usize;
                rgba[idx..idx + 4].copy_from_slice(&[255, 255, 255, (alpha * 255.0) as u8]);
            }
        }
    }
    rgba
}

/// Create the tray icon and Quit menu item. The returned `TrayIcon` must be
/// kept alive for the tray to stay visible.
pub fn create(proxy: EventLoopProxy<UserEvent>) -> anyhow::Result<TrayIcon> {
    let menu = Menu::new();
    let quit = MenuItem::new("Quit Frostfall", true, None);
    menu.append(&quit)?;
    let quit_id = quit.id().clone();

    let icon = Icon::from_rgba(icon_rgba(), 32, 32)?;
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
        let rgba = icon_rgba();
        assert_eq!(rgba.len(), 32 * 32 * 4);
        assert!(rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
        // Corners stay transparent.
        assert_eq!(rgba[3], 0);
    }
}
