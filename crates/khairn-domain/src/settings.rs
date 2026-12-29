use serde::{Deserialize, Serialize};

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
