use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CalendarSourceKind {
    IcsPath,
    MacosEventKit,
    LoopbackUrl,
}

impl CalendarSourceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::IcsPath => "icsPath",
            Self::MacosEventKit => "macosEventKit",
            Self::LoopbackUrl => "loopbackUrl",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarSourceConfig {
    pub id: String,
    pub kind: CalendarSourceKind,
    pub label: String,
    pub path_or_url: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    pub uid: String,
    pub title: String,
    pub start_ms: i64,
    pub end_ms: i64,
    #[serde(default)]
    pub attendees: Vec<String>,
    #[serde(default)]
    pub location: Option<String>,
    pub source_label: String,
}
