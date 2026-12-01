use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::monitor::{MonitorFilterConfig, MonitorId};
use super::preset::PresetDef;

pub const CURRENT_SCHEMA_VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkMode {
    #[default]
    Off,
    PresetsOnly,
    AllControls,
}

impl LinkMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Off => "Independent",
            Self::PresetsOnly => "Link Presets",
            Self::AllControls => "Link All Controls",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Self::Off => "Each monitor keeps its own preset and sliders.",
            Self::PresetsOnly => {
                "Selecting a preset applies it to all displays; fine sliders stay per-monitor."
            }
            Self::AllControls => {
                "All preset and slider edits mirror across every connected display."
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoPauseScope {
    #[default]
    AllDisplays,
    FocusedMonitorOnly,
}

impl AutoPauseScope {
    pub fn label(&self) -> &'static str {
        match self {
            Self::AllDisplays => "All displays",
            Self::FocusedMonitorOnly => "Focused display only",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    ObsidianForest,
    BotanicalPaper,
}

impl ThemeMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::ObsidianForest => "Obsidian Forest (Dark)",
            Self::BotanicalPaper => "Moss & Porcelain (Light)",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub per_monitor: HashMap<MonitorId, MonitorFilterConfig>,
    pub hotkey: Option<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            name: "Default Workspace".to_string(),
            description: "Everyday comfort profile across connected displays.".to_string(),
            per_monitor: HashMap::new(),
            hotkey: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleRule {
    pub enabled: bool,
    pub day_profile_id: String,
    pub day_hour: u8,
    pub day_minute: u8,
    pub night_profile_id: String,
    pub night_hour: u8,
    pub night_minute: u8,
}

impl Default for ScheduleRule {
    fn default() -> Self {
        Self {
            enabled: false,
            day_profile_id: "default".to_string(),
            day_hour: 8,
            day_minute: 0,
            night_profile_id: "coding_night".to_string(),
            night_hour: 20,
            night_minute: 0,
        }
    }
}

impl ScheduleRule {
    pub fn sanitized(mut self) -> Self {
        self.day_hour = self.day_hour.min(23);
        self.day_minute = self.day_minute.min(59);
        self.night_hour = self.night_hour.min(23);
        self.night_minute = self.night_minute.min(59);
        self
    }

    /// Evaluates which profile should be active at local `(hour, minute)`.
    /// Returns `None` if disabled or day/night triggers collide on the exact same minute.
    pub fn desired_profile_at(&self, hour: u8, minute: u8) -> Option<&str> {
        if !self.enabled {
            return None;
        }
        let now_mins = u16::from(hour.min(23)) * 60 + u16::from(minute.min(59));
        let day_mins = u16::from(self.day_hour.min(23)) * 60 + u16::from(self.day_minute.min(59));
        let night_mins =
            u16::from(self.night_hour.min(23)) * 60 + u16::from(self.night_minute.min(59));

        if day_mins == night_mins {
            return None;
        }

        let is_day = if day_mins < night_mins {
            now_mins >= day_mins && now_mins < night_mins
        } else {
            now_mins >= day_mins || now_mins < night_mins
        };

        if is_day {
            Some(self.day_profile_id.as_str())
        } else {
            Some(self.night_profile_id.as_str())
        }
    }

    pub fn has_conflict(&self) -> bool {
        self.enabled && self.day_hour == self.night_hour && self.day_minute == self.night_minute
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyConfig {
    pub toggle_pause: String,
    pub emergency_reset: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            toggle_pause: "Ctrl+Alt+P".to_string(),
            emergency_reset: "Ctrl+Alt+Shift+R".to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub schema_version: u32,
    pub master_enabled: bool,
    pub active_profile_id: String,
    pub default_profile_id: String,
    pub profiles: Vec<Profile>,
    pub custom_presets: Vec<PresetDef>,
    pub link_mode: LinkMode,
    pub theme_mode: ThemeMode,
    pub reduce_motion: bool,
    pub start_at_login: bool,
    pub start_minimized: bool,
    pub close_to_tray: bool,
    pub restore_on_quit: bool,
    pub first_run_tray_notice_shown: bool,
    pub schedule: ScheduleRule,
    pub excluded_apps: Vec<String>,
    pub app_auto_pause: bool,
    pub auto_pause_scope: AutoPauseScope,
    pub keep_alive_reapply: bool,
    pub keep_alive_interval_secs: u64,
    pub enable_overlay_fallback: bool,
    pub hotkeys: HotkeyConfig,
    pub measured_active_seconds_today: u64,
    pub measured_date_key: String,
    pub last_acknowledged_version: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            master_enabled: true,
            active_profile_id: "default".to_string(),
            default_profile_id: "default".to_string(),
            profiles: vec![
                Profile::default(),
                Profile {
                    id: "coding_night".to_string(),
                    name: "Midnight Coding".to_string(),
                    description: "Cool-neutral and low-blue setup for dark editors at night."
                        .to_string(),
                    per_monitor: HashMap::new(),
                    hotkey: None,
                },
                Profile {
                    id: "reading_mode".to_string(),
                    name: "Document & Paper".to_string(),
                    description: "Softened contrast and lifted black floor for long documents."
                        .to_string(),
                    per_monitor: HashMap::new(),
                    hotkey: None,
                },
            ],
            custom_presets: Vec::new(),
            link_mode: LinkMode::Off,
            theme_mode: ThemeMode::ObsidianForest,
            reduce_motion: false,
            start_at_login: false,
            start_minimized: false,
            close_to_tray: true,
            restore_on_quit: true,
            first_run_tray_notice_shown: false,
            schedule: ScheduleRule::default(),
            excluded_apps: vec![
                "Photoshop.exe".to_string(),
                "Figma.exe".to_string(),
                "Resolve.exe".to_string(),
                "Premiere.exe".to_string(),
                "Illustrator.exe".to_string(),
                "Lightroom.exe".to_string(),
            ],
            app_auto_pause: true,
            auto_pause_scope: AutoPauseScope::AllDisplays,
            keep_alive_reapply: true,
            keep_alive_interval_secs: 30,
            enable_overlay_fallback: true,
            hotkeys: HotkeyConfig::default(),
            measured_active_seconds_today: 0,
            measured_date_key: String::new(),
            last_acknowledged_version: None,
        }
    }
}

impl AppConfig {
    /// Sanitizes bounds, ensures at least one profile exists, and enforces unique profile IDs.
    pub fn sanitized(mut self) -> Self {
        self.schema_version = CURRENT_SCHEMA_VERSION;
        if self.profiles.is_empty() {
            self.profiles.push(Profile::default());
        }

        for p in &mut self.profiles {
            if p.name.trim().is_empty() {
                p.name = "Untitled Profile".to_string();
            }
            for cfg in p.per_monitor.values_mut() {
                *cfg = cfg.clone().sanitized();
            }
        }

        self.custom_presets = self
            .custom_presets
            .into_iter()
            .filter(|p| !p.id.trim().is_empty())
            .map(|mut p| {
                p.is_builtin = false;
                p.sanitized()
            })
            .collect();

        if !self
            .profiles
            .iter()
            .any(|p| p.id == self.default_profile_id)
        {
            self.default_profile_id = self.profiles[0].id.clone();
        }
        if !self.profiles.iter().any(|p| p.id == self.active_profile_id) {
            self.active_profile_id = self.default_profile_id.clone();
        }

        self.schedule = self.schedule.sanitized();
        if !self
            .profiles
            .iter()
            .any(|p| p.id == self.schedule.day_profile_id)
        {
            self.schedule.day_profile_id = self.default_profile_id.clone();
        }
        if !self
            .profiles
            .iter()
            .any(|p| p.id == self.schedule.night_profile_id)
        {
            self.schedule.night_profile_id = self.default_profile_id.clone();
        }

        self.keep_alive_interval_secs = self.keep_alive_interval_secs.clamp(5, 300);
        self.excluded_apps = self
            .excluded_apps
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        self
    }

    pub fn active_profile(&self) -> Option<&Profile> {
        self.profiles
            .iter()
            .find(|p| p.id == self.active_profile_id)
    }

    pub fn active_profile_mut(&mut self) -> Option<&mut Profile> {
        let id = self.active_profile_id.clone();
        self.profiles.iter_mut().find(|p| p.id == id)
    }
}

/// Legacy v0/v1 configuration schema for seamless non-destructive migration.
#[derive(Deserialize)]
pub struct LegacyAppConfigV1 {
    #[serde(default = "default_true")]
    pub master_enabled: bool,
    #[serde(default = "default_id")]
    pub active_profile_id: String,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub link_all_monitors: bool,
    #[serde(default)]
    pub start_at_login: bool,
    #[serde(default)]
    pub start_minimized: bool,
    #[serde(default)]
    pub schedule: LegacyScheduleRuleV1,
    #[serde(default)]
    pub excluded_apps: Vec<String>,
    #[serde(default = "default_true")]
    pub app_auto_pause: bool,
    #[serde(default = "default_true")]
    pub keep_alive_reapply: bool,
}

#[derive(Default, Deserialize)]
pub struct LegacyScheduleRuleV1 {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_id")]
    pub day_profile_id: String,
    #[serde(default = "default_day_hour")]
    pub day_time_hour: u8,
    #[serde(default = "default_id")]
    pub night_profile_id: String,
    #[serde(default = "default_night_hour")]
    pub night_time_hour: u8,
}

fn default_true() -> bool {
    true
}
fn default_id() -> String {
    "default".to_string()
}
fn default_day_hour() -> u8 {
    8
}
fn default_night_hour() -> u8 {
    20
}

impl From<LegacyAppConfigV1> for AppConfig {
    fn from(old: LegacyAppConfigV1) -> Self {
        let mut cfg = AppConfig {
            schema_version: CURRENT_SCHEMA_VERSION,
            master_enabled: old.master_enabled,
            active_profile_id: old.active_profile_id,
            profiles: old.profiles,
            link_mode: if old.link_all_monitors {
                LinkMode::AllControls
            } else {
                LinkMode::Off
            },
            start_at_login: old.start_at_login,
            start_minimized: old.start_minimized,
            schedule: ScheduleRule {
                enabled: old.schedule.enabled,
                day_profile_id: old.schedule.day_profile_id,
                day_hour: old.schedule.day_time_hour,
                day_minute: 0,
                night_profile_id: old.schedule.night_profile_id,
                night_hour: old.schedule.night_time_hour,
                night_minute: 0,
            },
            app_auto_pause: old.app_auto_pause,
            keep_alive_reapply: old.keep_alive_reapply,
            ..AppConfig::default()
        };
        if !old.excluded_apps.is_empty() {
            cfg.excluded_apps = old.excluded_apps;
        }
        cfg.sanitized()
    }
}
