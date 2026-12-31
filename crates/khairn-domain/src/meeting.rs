use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::ids::{MeetingId, SegmentId};
use crate::settings::AutoRecordMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecordingTrigger {
    #[default]
    Manual,
    Auto,
}

impl RecordingTrigger {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Auto => "auto",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            _ => Self::Manual,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoRecordPhase {
    #[default]
    Idle,
    Armed,
    Prompting,
    Recording,
    Paused,
    EndingGrace,
    Cooldown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedCall {
    pub app_id: String,
    pub app_label: String,
    pub process_name: String,
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoRecordStatus {
    pub phase: AutoRecordPhase,
    pub enabled: bool,
    pub mode: AutoRecordMode,
    pub active_call: Option<DetectedCall>,
    pub trigger_source: Option<RecordingTrigger>,
    pub grace_remaining_secs: Option<u16>,
    pub grace_total_secs: u16,
    pub cooldown_until_ms: Option<i64>,
    pub suppressed_apps: Vec<String>,
    pub suppression_notice: Option<String>,
}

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
    Paused,
    Stopped,
}

impl MeetingState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Recording => "recording",
            Self::Paused => "paused",
            Self::Stopped => "stopped",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "recording" => Self::Recording,
            "paused" => Self::Paused,
            _ => Self::Stopped,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingSpeaker {
    pub meeting_id: MeetingId,
    pub speaker_id: String,
    pub label: String,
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
    #[serde(default)]
    pub trigger_source: RecordingTrigger,
    #[serde(default)]
    pub detected_app: Option<String>,
    #[serde(default)]
    pub active_duration_ms: Option<i64>,
    #[serde(default)]
    pub calendar_event_uid: Option<String>,
    #[serde(default)]
    pub calendar_attendees: Vec<String>,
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
    #[serde(default)]
    pub trigger_source: RecordingTrigger,
    #[serde(default)]
    pub detected_app: Option<String>,
    #[serde(default)]
    pub active_duration_ms: Option<i64>,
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
    #[serde(default)]
    pub speaker_id: Option<String>,
    #[serde(default)]
    pub speaker_label: Option<String>,
}

impl TranscriptSegment {
    /// Resolves display speaker label while keeping channel 0 (`SelfUser`) pinned to `"You"`.
    pub fn resolved_speaker_label<'a>(
        &'a self,
        overrides: &'a HashMap<String, String>,
    ) -> &'a str {
        if self.speaker == Speaker::SelfUser {
            return "You";
        }
        if let Some(id) = self.speaker_id.as_deref() {
            if let Some(label) = overrides.get(id) {
                let trimmed = label.trim();
                if !trimmed.is_empty() {
                    return trimmed;
                }
            }
        }
        if let Some(label) = self.speaker_label.as_deref() {
            let trimmed = label.trim();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
        self.speaker.display_label()
    }
}
