use std::time::{SystemTime, UNIX_EPOCH};

use khairn_audio::WavReplayAudioAdapter;
use khairn_domain::{
    AudioCapturePort, CaptureMode, Meeting, MeetingId, MeetingRepository, MeetingSummary,
    SettingsRepository, SttEngine,
};
use serde::Deserialize;
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::events::emit_transcript_segment;
use crate::ipc_error::IpcError;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartMeetingInput {
    pub title: Option<String>,
    pub capture_mode: CaptureMode,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingIdInput {
    pub meeting_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListMeetingsInput {
    pub limit: Option<usize>,
}

#[tauri::command]
pub fn meeting_start(
    app: AppHandle,
    state: State<'_, AppState>,
    input: StartMeetingInput,
) -> Result<MeetingSummary, IpcError> {
    let settings = state.db.get_settings()?;
    let title = input.title.as_deref().unwrap_or("Untitled Meeting");
    let meeting = state.db.create_meeting(
        title,
        input.capture_mode,
        now_ms(),
        settings.active_profile.as_str(),
        None,
    )?;

    let mut seg_count = 0u64;
    if input.capture_mode == CaptureMode::Replay {
        let mut replay = WavReplayAudioAdapter::synthetic_demo();
        while let Ok(Some(frame)) = replay.next_frame() {
            if let Ok(Some(seg)) = state.stt.transcribe_frame(&meeting.id, &frame) {
                state.db.append_segment(&seg)?;
                emit_transcript_segment(&app, meeting.id.clone(), seg);
                seg_count += 1;
            }
        }
    }

    Ok(MeetingSummary {
        id: meeting.id,
        title: meeting.title,
        state: meeting.state,
        capture_mode: meeting.capture_mode,
        started_at_ms: meeting.started_at_ms,
        ended_at_ms: meeting.ended_at_ms,
        audio_retained: meeting.audio_retained,
        segment_count: seg_count,
        shorthand_count: 0,
    })
}

#[tauri::command]
pub fn meeting_stop(
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<MeetingSummary, IpcError> {
    let id = MeetingId::try_from_str(&input.meeting_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    let meeting = state.db.stop_meeting(&id, now_ms())?;
    let seg_count = state.db.list_segments(&id)?.len() as u64;
    let sh_count = state.db.list_shorthand(&id)?.len() as u64;
    Ok(MeetingSummary {
        id: meeting.id,
        title: meeting.title,
        state: meeting.state,
        capture_mode: meeting.capture_mode,
        started_at_ms: meeting.started_at_ms,
        ended_at_ms: meeting.ended_at_ms,
        audio_retained: meeting.audio_retained,
        segment_count: seg_count,
        shorthand_count: sh_count,
    })
}

#[tauri::command]
pub fn meeting_list(
    state: State<'_, AppState>,
    input: Option<ListMeetingsInput>,
) -> Result<Vec<MeetingSummary>, IpcError> {
    let limit = input.and_then(|i| i.limit).unwrap_or(50);
    Ok(state.db.list_meetings(limit)?)
}

#[tauri::command]
pub fn meeting_delete_audio(
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<Meeting, IpcError> {
    let id = MeetingId::try_from_str(&input.meeting_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    Ok(state.db.delete_meeting_audio(&id)?)
}
