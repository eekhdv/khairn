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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    /// Local recordings are saved by default and deletable per meeting.
    pub retain_audio_by_default: bool,
    pub theme: ThemePreference,
    pub active_profile: HardwareProfile,
    pub loopback_endpoint: Option<String>,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            retain_audio_by_default: true,
            theme: ThemePreference::System,
            active_profile: HardwareProfile::Balanced,
            loopback_endpoint: None,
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
