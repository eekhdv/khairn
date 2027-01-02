use serde::{Deserialize, Serialize};

use crate::calendar::CalendarSourceConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoRecordMode {
    #[default]
    Ask,
    Auto,
}

impl AutoRecordMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Auto => "auto",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            _ => Self::Ask,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedAppRule {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub is_custom: bool,
}

pub fn default_watched_apps() -> Vec<WatchedAppRule> {
    vec![
        WatchedAppRule {
            id: "zoom".to_owned(),
            label: "Zoom".to_owned(),
            enabled: true,
            is_custom: false,
        },
        WatchedAppRule {
            id: "browser".to_owned(),
            label: "Browser calls".to_owned(),
            enabled: true,
            is_custom: false,
        },
        WatchedAppRule {
            id: "teams".to_owned(),
            label: "Teams".to_owned(),
            enabled: true,
            is_custom: false,
        },
        WatchedAppRule {
            id: "slack".to_owned(),
            label: "Slack".to_owned(),
            enabled: true,
            is_custom: false,
        },
        WatchedAppRule {
            id: "discord".to_owned(),
            label: "Discord".to_owned(),
            enabled: false,
            is_custom: false,
        },
    ]
}

pub fn default_auto_record_mode() -> AutoRecordMode {
    AutoRecordMode::Ask
}

pub fn default_grace_secs() -> u16 {
    20
}

pub fn default_follow_device_switches() -> bool {
    true
}

pub fn default_calendar_auto_title() -> bool {
    true
}

pub fn default_diarization_enabled() -> bool {
    true
}

/// Normalizes auto-stop grace period to `{0, 15, 20, 30}` seconds (`0` disables auto-stop).
pub fn normalize_grace_period_secs(secs: u16) -> u16 {
    match secs {
        0 | 15 | 20 | 30 => secs,
        _ => 20,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HardwareProfile {
    Lite,
    Balanced,
    Pro,
}

impl HardwareProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Lite => "lite",
            Self::Balanced => "balanced",
            Self::Pro => "pro",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "lite" => Self::Lite,
            "pro" => Self::Pro,
            _ => Self::Balanced,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }
}

pub fn default_stt_language() -> String {
    "auto".to_owned()
}

pub fn default_open_quick_notes_on_record() -> bool {
    true
}

/// Normalizes user-selected speech-to-text language codes to `"auto"`, `"en"`, or `"ru"`.
pub fn normalize_stt_language(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "en" | "english" => "en".to_owned(),
        "ru" | "russian" => "ru".to_owned(),
        _ => "auto".to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    /// Local recordings are saved by default and deletable per meeting.
    pub retain_audio_by_default: bool,
    pub theme: ThemePreference,
    pub active_profile: HardwareProfile,
    pub loopback_endpoint: Option<String>,
    #[serde(default = "default_stt_language")]
    pub stt_language: String,
    #[serde(default = "default_open_quick_notes_on_record")]
    pub open_quick_notes_on_record: bool,
    #[serde(default)]
    pub auto_record_enabled: bool,
    #[serde(default = "default_auto_record_mode")]
    pub auto_record_mode: AutoRecordMode,
    #[serde(default = "default_grace_secs")]
    pub auto_record_grace_secs: u16,
    #[serde(default = "default_watched_apps")]
    pub watched_apps: Vec<WatchedAppRule>,
    #[serde(default)]
    pub suppressed_apps: Vec<String>,
    #[serde(default = "default_follow_device_switches")]
    pub follow_device_switches: bool,
    #[serde(default)]
    pub calendar_enabled: bool,
    #[serde(default = "default_calendar_auto_title")]
    pub calendar_auto_title: bool,
    #[serde(default)]
    pub calendar_sources: Vec<CalendarSourceConfig>,
    #[serde(default = "default_diarization_enabled")]
    pub diarization_enabled: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            retain_audio_by_default: true,
            theme: ThemePreference::System,
            active_profile: HardwareProfile::Balanced,
            loopback_endpoint: None,
            stt_language: default_stt_language(),
            open_quick_notes_on_record: default_open_quick_notes_on_record(),
            auto_record_enabled: false,
            auto_record_mode: default_auto_record_mode(),
            auto_record_grace_secs: default_grace_secs(),
            watched_apps: default_watched_apps(),
            suppressed_apps: Vec::new(),
            follow_device_switches: default_follow_device_switches(),
            calendar_enabled: false,
            calendar_auto_title: default_calendar_auto_title(),
            calendar_sources: Vec::new(),
            diarization_enabled: default_diarization_enabled(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareProfileProbe {
    pub os: String,
    pub arch: String,
    pub logical_cpus: usize,
    pub total_memory_mb: u64,
    pub gpu_vendor: Option<String>,
    pub acceleration: String,
    pub recommended_profile: HardwareProfile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModel {
    pub id: String,
    pub runtime: String,
    pub role: String,
    pub path: String,
    pub size_bytes: u64,
    pub blake3_prefix: String,
}
