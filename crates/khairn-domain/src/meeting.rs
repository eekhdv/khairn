use serde::{Deserialize, Serialize};

use crate::ids::{MeetingId, SegmentId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptureMode {
    Dual,
    MicOnly,
    Replay,
}

impl CaptureMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Dual => "dual",
            Self::MicOnly => "micOnly",
            Self::Replay => "replay",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "micOnly" => Self::MicOnly,
            "replay" => Self::Replay,
            _ => Self::Dual,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MeetingState {
    Recording,
    Stopped,
}

impl MeetingState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Recording => "recording",
            Self::Stopped => "stopped",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "recording" => Self::Recording,
            _ => Self::Stopped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Speaker {
    SelfUser,
    RemoteParticipants,
}

impl Speaker {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SelfUser => "selfUser",
            Self::RemoteParticipants => "remoteParticipants",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "remoteParticipants" => Self::RemoteParticipants,
            _ => Self::SelfUser,
        }
    }

    pub fn display_label(&self) -> &'static str {
        match self {
            Self::SelfUser => "You",
            Self::RemoteParticipants => "Remote",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioLevels {
    pub mic_rms: f32,
    pub system_rms: f32,
    pub echo_risk: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: MeetingId,
    pub title: String,
    pub state: MeetingState,
    pub capture_mode: CaptureMode,
    pub started_at_ms: i64,
    pub ended_at_ms: Option<i64>,
    pub audio_retained: bool,
    pub audio_path: Option<String>,
    pub profile_used: String,
    #[serde(default)]
    pub summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSummary {
    pub id: MeetingId,
    pub title: String,
    pub state: MeetingState,
    pub capture_mode: CaptureMode,
    pub started_at_ms: i64,
    pub ended_at_ms: Option<i64>,
    pub audio_retained: bool,
    pub segment_count: u64,
    pub shorthand_count: u64,
    #[serde(default)]
    pub summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSearchHit {
    pub meeting_id: MeetingId,
    pub title: String,
    pub snippet: String,
    pub matched_at_ms: i64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptSegment {
    pub id: SegmentId,
    pub meeting_id: MeetingId,
    pub speaker: Speaker,
    pub text: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub is_final: bool,
}
