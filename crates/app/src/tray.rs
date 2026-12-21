//! System tray icon + menu. The tray is the primary UI (AGENTS.md).

use muda::{CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::app::TrayAction;
use crate::settings::Settings;
use crate::toy::ToyKind;
use sim::{Intensity, Weather};

/// 32x32 RGBA app icon (the Frostfall snowman), generated from the master art.
const ICON_RGBA: &[u8] = include_bytes!("../assets/tray-icon-32.rgba");
const ICON_SIZE: u32 = 32;

/// Live handles to every menu item, so the check marks can follow the settings.
pub struct TrayMenu {
    _icon: TrayIcon,
    actions: Vec<(MenuId, TrayAction)>,
    effect_items: [(Weather, CheckMenuItem); Weather::COUNT],
    lightning: CheckMenuItem,
    low: CheckMenuItem,
    medium: CheckMenuItem,
    high: CheckMenuItem,
    fps30: CheckMenuItem,
    fps60: CheckMenuItem,
    pause: CheckMenuItem,
}

impl TrayMenu {
    pub fn new(settings: &Settings) -> anyhow::Result<Self> {
        let menu = Menu::new();

        let effects = Submenu::new("Effects", true);
        let snow = CheckMenuItem::new("Snow", true, settings.effects.snow, None);
        let sakura = CheckMenuItem::new("Sakura", true, settings.effects.sakura, None);
        let rain = CheckMenuItem::new("Rain", true, settings.effects.rain, None);
        let leaves = CheckMenuItem::new("Autumn Leaves", true, settings.effects.leaves, None);
        let starfall = CheckMenuItem::new("Starfall", true, settings.effects.starfall, None);
        let fireflies = CheckMenuItem::new("Fireflies", true, settings.effects.fireflies, None);
        let lightning = CheckMenuItem::new("Rain Lightning", true, settings.lightning, None);
        effects.append(&snow)?;
        effects.append(&sakura)?;
        effects.append(&rain)?;
        effects.append(&leaves)?;
        effects.append(&starfall)?;
        effects.append(&fireflies)?;
        effects.append(&PredefinedMenuItem::separator())?;
        effects.append(&lightning)?;

        let intensity = Submenu::new("Intensity", true);
        let current_intensity: Intensity = settings.intensity.into();
        let low = CheckMenuItem::new("Low", true, current_intensity == Intensity::Low, None);
        let medium =
            CheckMenuItem::new("Medium", true, current_intensity == Intensity::Medium, None);
        let high = CheckMenuItem::new("High", true, current_intensity == Intensity::High, None);
        intensity.append(&low)?;
        intensity.append(&medium)?;
        intensity.append(&high)?;

        let toys = Submenu::new("Pets & Toys", true);
        let add_cat = MenuItem::new("Add Cat Pet", true, None);
        let add_penguin = MenuItem::new("Add Penguin Pet", true, None);
        let add_bunny = MenuItem::new("Add Bunny Pet", true, None);
        let add_snowman = MenuItem::new("Add Snowman", true, None);
        let add_tree = MenuItem::new("Add Christmas Tree", true, None);
        let add_slingshot = MenuItem::new("Add Slingshot", true, None);
        let clear_toys = MenuItem::new("Clear All", true, None);
        toys.append(&add_cat)?;
        toys.append(&add_penguin)?;
        toys.append(&add_bunny)?;
        toys.append(&PredefinedMenuItem::separator())?;
        toys.append(&add_snowman)?;
        toys.append(&add_tree)?;
        toys.append(&add_slingshot)?;
        toys.append(&PredefinedMenuItem::separator())?;
        toys.append(&clear_toys)?;

        let fps = Submenu::new("Frame rate", true);
        let fps30 = CheckMenuItem::new("30 FPS", true, settings.fps_cap == 30, None);
        let fps60 = CheckMenuItem::new("60 FPS", true, settings.fps_cap == 60, None);
        fps.append(&fps30)?;
        fps.append(&fps60)?;

        let open_settings = MenuItem::new("Settings...", true, None);
        let pause = CheckMenuItem::new("Pause 1 hour", true, false, None);
        let quit = MenuItem::new("Quit Frostfall", true, None);

        menu.append(&open_settings)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&effects)?;
        menu.append(&intensity)?;
        menu.append(&toys)?;
        menu.append(&fps)?;
        menu.append(&pause)?;
        menu.append(&PredefinedMenuItem::separator())?;
        menu.append(&quit)?;

        let icon = Icon::from_rgba(ICON_RGBA.to_vec(), ICON_SIZE, ICON_SIZE)?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .with_tooltip("Frostfall")
            .build()?;

        let actions: Vec<(MenuId, TrayAction)> = vec![
            (open_settings.id().clone(), TrayAction::OpenSettings),
            (snow.id().clone(), TrayAction::ToggleEffect(Weather::Snow)),
            (
                sakura.id().clone(),
                TrayAction::ToggleEffect(Weather::Sakura),
            ),
            (rain.id().clone(), TrayAction::ToggleEffect(Weather::Rain)),
            (
                leaves.id().clone(),
                TrayAction::ToggleEffect(Weather::Leaves),
            ),
            (
                starfall.id().clone(),
                TrayAction::ToggleEffect(Weather::Starfall),
            ),
            (
                fireflies.id().clone(),
                TrayAction::ToggleEffect(Weather::Fireflies),
            ),
            (lightning.id().clone(), TrayAction::ToggleLightning),
            (low.id().clone(), TrayAction::SetIntensity(Intensity::Low)),
            (
                medium.id().clone(),
                TrayAction::SetIntensity(Intensity::Medium),
            ),
            (high.id().clone(), TrayAction::SetIntensity(Intensity::High)),
            (add_cat.id().clone(), TrayAction::SpawnToy(ToyKind::Cat)),
            (
                add_penguin.id().clone(),
                TrayAction::SpawnToy(ToyKind::Penguin),
            ),
            (add_bunny.id().clone(), TrayAction::SpawnToy(ToyKind::Bunny)),
            (
                add_snowman.id().clone(),
                TrayAction::SpawnToy(ToyKind::Snowman),
            ),
            (add_tree.id().clone(), TrayAction::SpawnToy(ToyKind::Tree)),
            (
                add_slingshot.id().clone(),
                TrayAction::SpawnToy(ToyKind::Slingshot),
            ),
            (clear_toys.id().clone(), TrayAction::ClearToys),
            (fps30.id().clone(), TrayAction::SetFpsCap(30)),
            (fps60.id().clone(), TrayAction::SetFpsCap(60)),
            (pause.id().clone(), TrayAction::TogglePause),
            (quit.id().clone(), TrayAction::Quit),
        ];

        Ok(Self {
            _icon: tray,
            actions,
            effect_items: [
                (Weather::Snow, snow),
                (Weather::Sakura, sakura),
                (Weather::Rain, rain),
                (Weather::Leaves, leaves),
                (Weather::Starfall, starfall),
                (Weather::Fireflies, fireflies),
            ],
            lightning,
            low,
            medium,
            high,
            fps30,
            fps60,
            pause,
        })
    }

    /// Map a menu selection back to its action.
    pub fn action_for(&self, id: &MenuId) -> Option<TrayAction> {
        self.actions
            .iter()
            .find(|(menu_id, _)| menu_id == id)
            .map(|(_, action)| *action)
    }

    /// Re-sync every check mark with the current state.
    pub fn sync(&self, settings: &Settings, paused: bool) {
        for (weather, item) in &self.effect_items {
            item.set_checked(settings.effects.enabled(*weather));
        }
        self.lightning.set_checked(settings.lightning);
        let intensity: Intensity = settings.intensity.into();
        self.low.set_checked(intensity == Intensity::Low);
        self.medium.set_checked(intensity == Intensity::Medium);
        self.high.set_checked(intensity == Intensity::High);
        self.fps30.set_checked(settings.fps_cap == 30);
        self.fps60.set_checked(settings.fps_cap == 60);
        self.pause.set_checked(paused);
    }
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
