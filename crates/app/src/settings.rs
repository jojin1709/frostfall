//! Persisted user settings: TOML in the OS config directory.
//!
//! Defaults follow AGENTS.md (first run): snow only, Low intensity, 30 FPS.
//! Writes are atomic (temp file + rename) so a crash never leaves a truncated
//! settings file. Unknown keys are ignored for forward compatibility.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Serializable mirror of `sim::Intensity` (sim stays dependency-free).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IntensitySetting {
    #[default]
    Low,
    Medium,
    High,
}

impl From<IntensitySetting> for sim::Intensity {
    fn from(value: IntensitySetting) -> Self {
        match value {
            IntensitySetting::Low => sim::Intensity::Low,
            IntensitySetting::Medium => sim::Intensity::Medium,
            IntensitySetting::High => sim::Intensity::High,
        }
    }
}

impl From<sim::Intensity> for IntensitySetting {
    fn from(value: sim::Intensity) -> Self {
        match value {
            sim::Intensity::Low => IntensitySetting::Low,
            sim::Intensity::Medium => IntensitySetting::Medium,
            sim::Intensity::High => IntensitySetting::High,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub snow: bool,
    pub sakura: bool,
    pub rain: bool,
    pub leaves: bool,
    pub starfall: bool,
    pub fireflies: bool,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            snow: true,
            sakura: false,
            rain: false,
            leaves: false,
            starfall: false,
            fireflies: false,
        }
    }
}

impl Effects {
    pub fn any(&self) -> bool {
        self.snow || self.sakura || self.rain || self.leaves || self.starfall || self.fireflies
    }

    pub fn enabled(&self, weather: sim::Weather) -> bool {
        match weather {
            sim::Weather::Snow => self.snow,
            sim::Weather::Sakura => self.sakura,
            sim::Weather::Rain => self.rain,
            sim::Weather::Leaves => self.leaves,
            sim::Weather::Starfall => self.starfall,
            sim::Weather::Fireflies => self.fireflies,
        }
    }

    pub fn set(&mut self, weather: sim::Weather, enabled: bool) {
        match weather {
            sim::Weather::Snow => self.snow = enabled,
            sim::Weather::Sakura => self.sakura = enabled,
            sim::Weather::Rain => self.rain = enabled,
            sim::Weather::Leaves => self.leaves = enabled,
            sim::Weather::Starfall => self.starfall = enabled,
            sim::Weather::Fireflies => self.fireflies = enabled,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub effects: Effects,
    pub intensity: IntensitySetting,
    pub fps_cap: u32,
    pub pause_on_fullscreen: bool,
    pub lightning: bool,
    pub pack_dir: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            effects: Effects::default(),
            intensity: IntensitySetting::default(),
            fps_cap: 30,
            pause_on_fullscreen: true,
            lightning: false,
            pack_dir: None,
        }
    }
}

impl Settings {
    /// Clamp values from a hand-edited file into the supported ranges.
    pub fn sanitize(&mut self) {
        if self.fps_cap != 60 {
            self.fps_cap = 30;
        }
    }

    pub fn path() -> PathBuf {
        platform::config_dir().join("settings.toml")
    }

    pub fn load() -> Self {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Settings>(&text) {
                Ok(mut settings) => {
                    settings.sanitize();
                    settings
                }
                Err(err) => {
                    tracing::warn!("invalid settings file {path:?}: {err}; using defaults");
                    Settings::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(err) => {
                tracing::warn!("could not read settings file {path:?}: {err}; using defaults");
                Settings::default()
            }
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self)?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_first_run_rules() {
        let s = Settings::default();
        assert!(s.effects.snow);
        assert!(!s.effects.sakura);
        assert!(!s.effects.rain);
        assert_eq!(s.intensity, IntensitySetting::Low);
        assert_eq!(s.fps_cap, 30);
        assert!(s.pause_on_fullscreen);
    }

    #[test]
    fn round_trips_through_toml() {
        let s = Settings {
            effects: Effects {
                snow: true,
                sakura: true,
                rain: false,
                leaves: true,
                starfall: false,
                fireflies: true,
            },
            intensity: IntensitySetting::High,
            fps_cap: 60,
            pause_on_fullscreen: false,
            lightning: true,
            pack_dir: Some(PathBuf::from("packs/winter")),
        };
        let text = toml::to_string_pretty(&s).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn garbage_falls_back_to_defaults_without_panicking() {
        assert!(toml::from_str::<Settings>("not = [valid").is_err());
        let partial: Settings = toml::from_str("fps_cap = 60").unwrap();
        assert_eq!(partial.fps_cap, 60);
        assert!(partial.effects.snow);
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let s: Settings = toml::from_str("future_option = true\nfps_cap = 60").unwrap();
        assert_eq!(s.fps_cap, 60);
    }

    #[test]
    fn sanitize_clamps_fps_cap() {
        let mut s = Settings {
            fps_cap: 144,
            ..Settings::default()
        };
        s.sanitize();
        assert_eq!(s.fps_cap, 30);
    }

    #[test]
    fn effects_map_to_weather() {
        let effects = Effects::default();
        assert!(effects.enabled(sim::Weather::Snow));
        assert!(!effects.enabled(sim::Weather::Rain));
        assert!(effects.any());
    }
}
