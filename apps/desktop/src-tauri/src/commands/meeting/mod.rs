mod diarizer_worker;
mod recording_worker;
mod stt_prompt;
mod utterance_buffer;

use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use khairn_audio::{
    promote_staged_recording, remove_staged_recording_safely, safe_staging_recording_path,
    start_live_capture_with_options, WavRecordingWriter, WavReplayAudioAdapter,
};
use khairn_domain::{
    AudioCapturePort, CaptureMode, ContextCardRepository, DetectedCall, EnhancedBlock, Meeting,
    MeetingId, MeetingRepository, MeetingSpeaker, MeetingState, MeetingSummary, RecordingTrigger,
    SettingsRepository, ShorthandBlock, SttEngine, TranscriptSegment,
};
use khairn_inference::resolve_embedding_engine_with_models_dir;
use khairn_rag::ContextCardGate;
use khairn_stt::{TranscriptStabilizer, VadGate};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::app_state::{AppState, RecordingControl};
use crate::call_toast_window::hide_call_toast_window;
use crate::commands::notes::run_summary_and_queued_export;
use crate::events::{
    emit_audio_levels, emit_auto_record_state, emit_context_card, emit_meeting_speakers_changed,
    emit_meeting_state, emit_meeting_summary, emit_transcript_segment,
};
use crate::ipc_error::IpcError;
use crate::quick_notes_window::{
    close_quick_notes_window, open_or_focus_quick_notes_window, QUICK_NOTES_WINDOW_LABEL,
};
use crate::tray::sync_tray_state;

use self::recording_worker::{spawn_live_recording_worker, LiveRecordingWorkerArgs};
use self::stt_prompt::{format_title_with_app, is_auto_generated_title};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartMeetingInput {
    pub title: Option<String>,
    pub capture_mode: CaptureMode,
    pub resume_draft_meeting_id: Option<String>,
    pub trigger_source: Option<RecordingTrigger>,
    pub detected_app: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscardMeetingResponse {
    pub discarded: bool,
    pub suppressed_app: Option<String>,
    pub suppression_notice: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetQuickNotesPinInput {
    pub pinned: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickNotesPinResponse {
    pub pinned: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusedResponse {
    pub focused: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingIdInput {
    pub meeting_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteMeetingInput {
    pub meeting_id: String,
    pub delete_audio: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListMeetingsInput {
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDraftMeetingInput {
    pub title: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameMeetingInput {
    pub meeting_id: String,
    pub title: String,
    pub detected_app: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameSpeakerInput {
    pub meeting_id: String,
    pub speaker_id: String,
    pub label: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingDetailPayload {
    pub meeting: Meeting,
    pub segments: Vec<TranscriptSegment>,
    pub shorthand: Vec<ShorthandBlock>,
    pub enhanced: Vec<EnhancedBlock>,
    pub speakers: Vec<MeetingSpeaker>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedResponse {
    pub deleted: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedResponse {
    pub opened: bool,
}

fn parse_meeting_id(raw: &str) -> Result<MeetingId, IpcError> {
    MeetingId::try_from_str(raw).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })
}

pub fn start_meeting_internal(
    app: &AppHandle,
    state: &AppState,
    input: StartMeetingInput,
    detected_call: Option<DetectedCall>,
) -> Result<MeetingSummary, IpcError> {
    state.stop_mic_meter();
    state.stop_active_recording(None, false);
    hide_call_toast_window(app);

    let settings = state.db.get_settings()?;
    let raw_title = input.title.as_deref().unwrap_or("Untitled Meeting");
    let trigger_source = input.trigger_source.unwrap_or(RecordingTrigger::Manual);
    let detected_app = input
        .detected_app
        .clone()
        .or_else(|| detected_call.as_ref().map(|c| c.app_label.clone()));

    let started_ts = now_ms();
    let matched_event = if settings.calendar_enabled {
        let cal = crate::calendar::load_upcoming_calendar_events(
            &settings,
            started_ts,
            4,
            false,
            Some(&state.macos_calendar_permission),
        );
        crate::calendar::match_calendar_event_for_start(&cal.events, started_ts).cloned()
    } else {
        None
    };

    let resolved_title = match matched_event {
        Some(ref ev) if settings.calendar_auto_title && is_auto_generated_title(raw_title) => {
            if trigger_source == RecordingTrigger::Auto {
                format_title_with_app(&ev.title, detected_app.as_deref())
            } else {
                ev.title.clone()
            }
        }
        _ => raw_title.to_owned(),
    };
    let title = resolved_title.as_str();
    let calendar_attendees = matched_event
        .as_ref()
        .map(|ev| ev.attendees.clone())
        .unwrap_or_default();

    // Start live OS audio before creating the DB row so device/permission failures
    // never leave orphan meetings behind.
    let live_adapter = if input.capture_mode == CaptureMode::Replay {
        None
    } else {
        Some(start_live_capture_with_options(
            input.capture_mode,
            settings.follow_device_switches,
        )?)
    };

    let promoted = input
        .resume_draft_meeting_id
        .as_deref()
        .and_then(|raw| parse_meeting_id(raw).ok())
        .and_then(|draft_id| {
            state
                .db
                .promote_draft_meeting_to_recording(
                    &draft_id,
                    title,
                    input.capture_mode,
                    started_ts,
                    settings.active_profile.as_str(),
                )
                .ok()
        });

    let mut meeting = match promoted {
        Some(m) => m,
        None => state.db.create_meeting(
            title,
            input.capture_mode,
            started_ts,
            settings.active_profile.as_str(),
            None,
        )?,
    };

    if let Err(err) =
        state
            .db
            .set_meeting_trigger_metadata(&meeting.id, trigger_source, detected_app.as_deref())
    {
        tracing::warn!("unable to persist meeting trigger metadata: {err}");
    } else {
        meeting.trigger_source = trigger_source;
        meeting.detected_app = detected_app.clone();
    }

    if let Some(ref ev) = matched_event {
        if let Err(err) =
            state
                .db
                .set_meeting_calendar_context(&meeting.id, Some(&ev.uid), &ev.attendees)
        {
            tracing::warn!("unable to persist meeting calendar context: {err}");
        } else {
            meeting.calendar_event_uid = Some(ev.uid.clone());
            meeting.calendar_attendees = ev.attendees.clone();
        }
    }

    let mut seg_count = 0u64;

    let mut staged_audio_path = None;
    let mut writer = if settings.retain_audio_by_default {
        match safe_staging_recording_path(&state.paths.staging_dir, &meeting.id)
            .and_then(|path| WavRecordingWriter::create(&path, 16_000).map(|w| (path, w)))
        {
            Ok((path, w)) => {
                let path_str = path.to_string_lossy().into_owned();
                if let Err(err) = state
                    .db
                    .set_meeting_audio_path(&meeting.id, Some(&path_str))
                {
                    tracing::warn!("unable to persist staged meeting audio path: {err}");
                } else {
                    meeting.audio_path = Some(path_str);
                }
                staged_audio_path = Some(path);
                Some(w)
            }
            Err(err) => {
                tracing::warn!("unable to initialize staged recording writer: {err}");
                None
            }
        }
    } else {
        None
    };

    if let Some(adapter) = live_adapter {
        let session = spawn_live_recording_worker(LiveRecordingWorkerArgs {
            app: app.clone(),
            db: state.db.clone(),
            meeting_id: meeting.id.clone(),
            meeting_title: meeting.title.clone(),
            attendees: calendar_attendees,
            models_dir: state.paths.models_dir.clone(),
            data_dir: state.paths.data_dir.clone(),
            summarizing: Arc::clone(&state.summarizing_meetings),
            queued_exports: Arc::clone(&state.queued_markdown_exports),
            settings: settings.clone(),
            capture_mode: input.capture_mode,
            adapter,
            writer,
            staged_audio_path: staged_audio_path.clone(),
            trigger_source,
            detected_app: detected_app.clone(),
        });
        if let Ok(mut slot) = state.active_recording.lock() {
            *slot = Some(session);
        }
    } else if input.capture_mode == CaptureMode::Replay {
        let mut replay = WavReplayAudioAdapter::synthetic_demo();
        let mut stabilizer = TranscriptStabilizer::new(VadGate::default(), 600, 8_000);
        while let Ok(Some(frame)) = replay.next_frame() {
            emit_audio_levels(app, meeting.id.clone(), replay.levels());
            if let Some(ref mut wav) = writer {
                if let Err(err) = wav.write_frame(&frame) {
                    tracing::warn!("failed writing replay frame to wav: {err}");
                }
            }
            if let Ok(Some(hyp)) = state.stt.transcribe_frame(&meeting.id, &frame) {
                for seg in stabilizer.ingest(
                    &meeting.id,
                    frame.speaker,
                    frame.start_ms,
                    &frame.samples,
                    &hyp.text,
                ) {
                    if seg.is_final {
                        state.db.append_segment(&seg)?;
                    }
                    emit_transcript_segment(app, meeting.id.clone(), seg);
                }
            }
        }
        for committed in stabilizer.flush(&meeting.id) {
            state.db.append_segment(&committed)?;
            emit_transcript_segment(app, meeting.id.clone(), committed);
        }
        if let Some(wav) = writer {
            if let Err(err) = wav.finish() {
                tracing::warn!("failed finalizing local wav recording: {err}");
            }
        }
        if let Some(ref staged) = staged_audio_path {
            if let Ok(promoted_path) =
                promote_staged_recording(staged, &state.paths.recordings_dir, &meeting.id)
            {
                let path_str = promoted_path.to_string_lossy().into_owned();
                let _ = state
                    .db
                    .set_meeting_audio_path(&meeting.id, Some(&path_str));
            }
        }
        let segments = state.db.list_segments(&meeting.id)?;
        seg_count = u64::try_from(segments.len()).unwrap_or(0);
        if let Ok(embedder) =
            resolve_embedding_engine_with_models_dir(&settings, &state.paths.models_dir, None)
        {
            let mut gate = ContextCardGate::default();
            if let Ok(Some(card)) = gate.evaluate_window(
                &meeting.id,
                &segments,
                now_ms(),
                &state.db,
                embedder.as_ref(),
            ) {
                if state.db.save_context_card(&card).is_ok() {
                    emit_context_card(app, meeting.id.clone(), card);
                }
            }
        }
    }

    if let Ok(mut sm) = state.auto_record.lock() {
        sm.on_recording_started(meeting.id.clone(), trigger_source, detected_call);
        emit_auto_record_state(app, sm.status(now_ms()));
    }
    sync_tray_state(app);

    emit_meeting_state(app, meeting.id.clone(), MeetingState::Recording, 0);
    crate::commands::kb::spawn_background_embedding_reindex_if_needed(app);

    if settings.open_quick_notes_on_record {
        open_or_focus_quick_notes_window(app);
    }

    let sh_count = u64::try_from(state.db.list_shorthand(&meeting.id)?.len()).unwrap_or(0);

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
        summary: meeting.summary,
        trigger_source: meeting.trigger_source,
        detected_app: meeting.detected_app,
        active_duration_ms: meeting.active_duration_ms,
    })
}

#[tauri::command]
pub fn meeting_start(
    app: AppHandle,
    state: State<'_, AppState>,
    input: StartMeetingInput,
) -> Result<MeetingSummary, IpcError> {
    start_meeting_internal(&app, &state, input, None)
}

pub fn stop_meeting_internal(
    app: &AppHandle,
    state: &AppState,
    id: &MeetingId,
) -> Result<MeetingSummary, IpcError> {
    let has_live_session = state
        .active_recording
        .lock()
        .ok()
        .map(|guard| guard.as_ref().is_some_and(|s| &s.meeting_id == id))
        .unwrap_or(false);
    if has_live_session {
        if let Ok(mut guard) = state.summarizing_meetings.lock() {
            guard.insert(id.clone());
        }
    }

    let stopped_session = state.stop_active_recording(Some(id), true);
    let had_live_worker = stopped_session.is_some();
    if let Some(ref info) = stopped_session {
        if info.active_elapsed_ms > 0 {
            let _ = state
                .db
                .set_meeting_active_duration(id, info.active_elapsed_ms);
        }
        if let Some(ref staged) = info.staged_audio_path {
            match promote_staged_recording(staged, &state.paths.recordings_dir, id) {
                Ok(dest) => {
                    let path_str = dest.to_string_lossy().into_owned();
                    let _ = state.db.set_meeting_audio_path(id, Some(&path_str));
                }
                Err(err) => {
                    tracing::warn!("unable to promote staged recording: {err}");
                }
            }
        }
    }

    close_quick_notes_window(app);
    hide_call_toast_window(app);
    let ended_ms = now_ms();
    let meeting = state.db.stop_meeting(id, ended_ms)?;
    let seg_count = u64::try_from(state.db.list_segments(id)?.len()).unwrap_or(0);
    let sh_count = u64::try_from(state.db.list_shorthand(id)?.len()).unwrap_or(0);
    let reported_elapsed_ms = meeting
        .active_duration_ms
        .unwrap_or_else(|| ended_ms.saturating_sub(meeting.started_at_ms));
    emit_meeting_state(
        app,
        meeting.id.clone(),
        MeetingState::Stopped,
        reported_elapsed_ms,
    );

    if let Ok(mut sm) = state.auto_record.lock() {
        sm.on_stop_saved(Some(id));
        emit_auto_record_state(app, sm.status(ended_ms));
    }
    sync_tray_state(app);

    if had_live_worker {
        emit_meeting_summary(app, meeting.id.clone(), None, "generating");
    } else if seg_count > 0 || sh_count > 0 {
        if let Ok(mut guard) = state.summarizing_meetings.lock() {
            guard.insert(meeting.id.clone());
        }
        emit_meeting_summary(app, meeting.id.clone(), None, "generating");
        let sum_app = app.clone();
        let sum_db = state.db.clone();
        let sum_models_dir = state.paths.models_dir.clone();
        let sum_data_dir = state.paths.data_dir.clone();
        let sum_summarizing = Arc::clone(&state.summarizing_meetings);
        let sum_queued_exports = Arc::clone(&state.queued_markdown_exports);
        let sum_meeting_id = meeting.id.clone();
        thread::spawn(move || {
            run_summary_and_queued_export(
                sum_app,
                sum_db,
                sum_models_dir,
                sum_data_dir,
                sum_summarizing,
                sum_queued_exports,
                sum_meeting_id,
            );
        });
    } else if let Ok(mut guard) = state.summarizing_meetings.lock() {
        guard.remove(&meeting.id);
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
        shorthand_count: sh_count,
        summary: meeting.summary,
        trigger_source: meeting.trigger_source,
        detected_app: meeting.detected_app,
        active_duration_ms: meeting.active_duration_ms,
    })
}

#[tauri::command]
pub fn meeting_stop(
    app: AppHandle,
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<MeetingSummary, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    stop_meeting_internal(&app, &state, &id)
}

pub fn pause_meeting_internal(
    app: &AppHandle,
    state: &AppState,
    id: &MeetingId,
) -> Result<MeetingSummary, IpcError> {
    let cmd_tx = state
        .active_recording
        .lock()
        .ok()
        .and_then(|guard| {
            guard
                .as_ref()
                .filter(|s| &s.meeting_id == id)
                .map(|s| s.pause_cmd_tx.clone())
        })
        .ok_or_else(|| IpcError {
            code: "NOT_FOUND".to_owned(),
            message: "No active recording session matches this meeting.".to_owned(),
            retryable: false,
        })?;

    let (reply_tx, reply_rx) = mpsc::channel();
    cmd_tx
        .send(RecordingControl::Pause(reply_tx))
        .map_err(|_| IpcError {
            code: "AUDIO_DEVICE_UNAVAILABLE".to_owned(),
            message: "Recording worker is no longer active.".to_owned(),
            retryable: false,
        })?;
    let active_ms = reply_rx
        .recv_timeout(Duration::from_secs(3))
        .map_err(|_| IpcError {
            code: "AUDIO_DEVICE_UNAVAILABLE".to_owned(),
            message: "Timed out waiting to pause audio capture.".to_owned(),
            retryable: true,
        })?
        .map_err(|msg| IpcError {
            code: "AUDIO_DEVICE_UNAVAILABLE".to_owned(),
            message: msg,
            retryable: true,
        })?;

    let meeting = state.db.set_meeting_paused(id, true, active_ms)?;
    let seg_count = u64::try_from(state.db.list_segments(id)?.len()).unwrap_or(0);
    let sh_count = u64::try_from(state.db.list_shorthand(id)?.len()).unwrap_or(0);
    emit_meeting_state(app, meeting.id.clone(), MeetingState::Paused, active_ms);
    if let Ok(mut sm) = state.auto_record.lock() {
        let _ = sm.on_paused(id);
        emit_auto_record_state(app, sm.status(now_ms()));
    }
    sync_tray_state(app);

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
        summary: meeting.summary,
        trigger_source: meeting.trigger_source,
        detected_app: meeting.detected_app,
        active_duration_ms: meeting.active_duration_ms,
    })
}

#[tauri::command]
pub fn meeting_pause(
    app: AppHandle,
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<MeetingSummary, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    pause_meeting_internal(&app, &state, &id)
}

pub fn resume_meeting_internal(
    app: &AppHandle,
    state: &AppState,
    id: &MeetingId,
) -> Result<MeetingSummary, IpcError> {
    let cmd_tx = state
        .active_recording
        .lock()
        .ok()
        .and_then(|guard| {
            guard
                .as_ref()
                .filter(|s| &s.meeting_id == id)
                .map(|s| s.pause_cmd_tx.clone())
        })
        .ok_or_else(|| IpcError {
            code: "NOT_FOUND".to_owned(),
            message: "No active recording session matches this meeting.".to_owned(),
            retryable: false,
        })?;

    let (reply_tx, reply_rx) = mpsc::channel();
    cmd_tx
        .send(RecordingControl::Resume(reply_tx))
        .map_err(|_| IpcError {
            code: "AUDIO_DEVICE_UNAVAILABLE".to_owned(),
            message: "Recording worker is no longer active.".to_owned(),
            retryable: false,
        })?;
    let active_ms = reply_rx
        .recv_timeout(Duration::from_secs(5))
        .map_err(|_| IpcError {
            code: "AUDIO_DEVICE_UNAVAILABLE".to_owned(),
            message: "Timed out waiting to resume audio capture.".to_owned(),
            retryable: true,
        })?
        .map_err(|msg| IpcError {
            code: "AUDIO_DEVICE_UNAVAILABLE".to_owned(),
            message: msg,
            retryable: true,
        })?;

    let meeting = state.db.set_meeting_paused(id, false, active_ms)?;
    let seg_count = u64::try_from(state.db.list_segments(id)?.len()).unwrap_or(0);
    let sh_count = u64::try_from(state.db.list_shorthand(id)?.len()).unwrap_or(0);
    emit_meeting_state(app, meeting.id.clone(), MeetingState::Recording, active_ms);
    if let Ok(mut sm) = state.auto_record.lock() {
        let _ = sm.on_resumed(id);
        emit_auto_record_state(app, sm.status(now_ms()));
    }
    sync_tray_state(app);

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
        summary: meeting.summary,
        trigger_source: meeting.trigger_source,
        detected_app: meeting.detected_app,
        active_duration_ms: meeting.active_duration_ms,
    })
}

#[tauri::command]
pub fn meeting_resume(
    app: AppHandle,
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<MeetingSummary, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    resume_meeting_internal(&app, &state, &id)
}

pub fn discard_meeting_internal(
    app: &AppHandle,
    state: &AppState,
    id: &MeetingId,
) -> Result<DiscardMeetingResponse, IpcError> {
    let stopped_session = state.stop_active_recording(Some(id), false);
    if let Some(ref info) = stopped_session {
        if let Some(ref staged) = info.staged_audio_path {
            if let Err(err) = remove_staged_recording_safely(&state.paths.staging_dir, staged) {
                tracing::warn!("unable to remove staged recording on discard: {err}");
            }
        }
    }
    if let Ok(existing) = state.db.get_meeting(id) {
        if let Some(ref raw_audio_path) = existing.audio_path {
            let p = std::path::Path::new(raw_audio_path);
            let _ = remove_staged_recording_safely(&state.paths.staging_dir, p);
        }
    }
    let _ = state.db.discard_meeting_completely(id);
    close_quick_notes_window(app);
    hide_call_toast_window(app);
    emit_meeting_state(app, id.clone(), MeetingState::Stopped, 0);

    let now = now_ms();
    let mut suppressed_app = None;
    let mut suppression_notice = None;
    if let Ok(mut sm) = state.auto_record.lock() {
        if let Some(crate::auto_record::AutoRecordEffect::SuppressApp { app_id, .. }) =
            sm.on_discard(now)
        {
            suppressed_app = Some(app_id.clone());
            if let Ok(mut settings) = state.db.get_settings() {
                if !settings
                    .suppressed_apps
                    .iter()
                    .any(|s| s.eq_ignore_ascii_case(&app_id))
                {
                    settings.suppressed_apps.push(app_id);
                    let _ = state.db.update_settings(&settings);
                }
            }
        }
        let status = sm.status(now);
        suppression_notice = status.suppression_notice.clone();
        emit_auto_record_state(app, status);
    }
    sync_tray_state(app);

    Ok(DiscardMeetingResponse {
        discarded: true,
        suppressed_app,
        suppression_notice,
    })
}

#[tauri::command]
pub fn meeting_discard(
    app: AppHandle,
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<DiscardMeetingResponse, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    discard_meeting_internal(&app, &state, &id)
}

#[tauri::command]
pub fn meeting_get_active(
    state: State<'_, AppState>,
) -> Result<Option<MeetingDetailPayload>, IpcError> {
    let active_id = state
        .active_recording
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|sess| sess.meeting_id.clone()));

    let target_id = match active_id {
        Some(id) => Some(id),
        None => state
            .db
            .list_meetings(5)?
            .into_iter()
            .find(|m| matches!(m.state, MeetingState::Recording | MeetingState::Paused))
            .map(|m| m.id),
    };

    let Some(id) = target_id else {
        return Ok(None);
    };

    let meeting = match state.db.get_meeting(&id) {
        Ok(m) => m,
        Err(_) => return Ok(None),
    };
    let segments = state.db.list_segments(&id)?;
    let shorthand = state.db.list_shorthand(&id)?;
    let enhanced = state.db.list_enhanced_blocks(&id)?;
    let speakers = state.db.list_meeting_speakers(&id)?;
    Ok(Some(MeetingDetailPayload {
        meeting,
        segments,
        shorthand,
        enhanced,
        speakers,
    }))
}

#[tauri::command]
pub fn meeting_set_quick_notes_pin(
    app: AppHandle,
    input: SetQuickNotesPinInput,
) -> Result<QuickNotesPinResponse, IpcError> {
    let Some(win) = app.get_webview_window(QUICK_NOTES_WINDOW_LABEL) else {
        return Err(IpcError {
            code: "NOT_FOUND".to_owned(),
            message: "Quick Notes window is not currently open.".to_owned(),
            retryable: false,
        });
    };
    match win.set_always_on_top(input.pinned) {
        Ok(()) => Ok(QuickNotesPinResponse {
            pinned: input.pinned,
        }),
        Err(err) => {
            tracing::warn!("unable to update quick-notes always-on-top: {err}");
            Ok(QuickNotesPinResponse { pinned: false })
        }
    }
}

#[tauri::command]
pub fn meeting_focus_main(app: AppHandle) -> Result<FocusedResponse, IpcError> {
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        if let Err(err) = main_win.set_focus() {
            tracing::warn!("unable to focus main window: {err}");
            return Ok(FocusedResponse { focused: false });
        }
        Ok(FocusedResponse { focused: true })
    } else {
        Ok(FocusedResponse { focused: false })
    }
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
pub fn meeting_get(
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<MeetingDetailPayload, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    let meeting = state.db.get_meeting(&id)?;
    let segments = state.db.list_segments(&id)?;
    let shorthand = state.db.list_shorthand(&id)?;
    let enhanced = state.db.list_enhanced_blocks(&id)?;
    let speakers = state.db.list_meeting_speakers(&id)?;
    Ok(MeetingDetailPayload {
        meeting,
        segments,
        shorthand,
        enhanced,
        speakers,
    })
}

#[tauri::command]
pub fn meeting_rename_speaker(
    app: AppHandle,
    state: State<'_, AppState>,
    input: RenameSpeakerInput,
) -> Result<Vec<MeetingSpeaker>, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    let updated = state
        .db
        .rename_meeting_speaker(&id, &input.speaker_id, &input.label)?;
    emit_meeting_speakers_changed(&app, id, updated.clone());
    Ok(updated)
}

#[tauri::command]
pub fn meeting_delete(
    state: State<'_, AppState>,
    input: DeleteMeetingInput,
) -> Result<DeletedResponse, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    state.stop_active_recording(Some(&id), false);
    state.db.delete_meeting(&id, input.delete_audio)?;
    Ok(DeletedResponse { deleted: true })
}

#[tauri::command]
pub fn meeting_delete_audio(
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<Meeting, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    Ok(state.db.delete_meeting_audio(&id)?)
}

#[tauri::command]
pub fn meeting_create_draft(
    state: State<'_, AppState>,
    input: CreateDraftMeetingInput,
) -> Result<MeetingSummary, IpcError> {
    let settings = state.db.get_settings()?;
    let title = input
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Untitled Notes");
    let ts = now_ms();
    let created = state.db.create_meeting(
        title,
        CaptureMode::MicOnly,
        ts,
        settings.active_profile.as_str(),
        None,
    )?;
    let stopped = state.db.stop_meeting(&created.id, ts)?;
    Ok(MeetingSummary {
        id: stopped.id,
        title: stopped.title,
        state: stopped.state,
        capture_mode: stopped.capture_mode,
        started_at_ms: stopped.started_at_ms,
        ended_at_ms: stopped.ended_at_ms,
        audio_retained: false,
        segment_count: 0,
        shorthand_count: 0,
        summary: None,
        trigger_source: stopped.trigger_source,
        detected_app: stopped.detected_app,
        active_duration_ms: stopped.active_duration_ms,
    })
}

#[tauri::command]
pub fn meeting_rename(
    state: State<'_, AppState>,
    input: RenameMeetingInput,
) -> Result<Meeting, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    let trimmed = input.title.trim();
    if trimmed.is_empty() {
        return Err(IpcError {
            code: "VALIDATION_ERROR".to_owned(),
            message: "Meeting title must not be empty.".to_owned(),
            retryable: false,
        });
    }
    let final_title = format_title_with_app(trimmed, input.detected_app.as_deref());
    Ok(state.db.rename_meeting(&id, &final_title)?)
}

#[tauri::command]
pub fn meeting_open_audio_folder(
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<OpenedResponse, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    let meeting = state.db.get_meeting(&id)?;
    let Some(raw_audio_path) = meeting.audio_path else {
        return Err(IpcError {
            code: "NOT_FOUND".to_owned(),
            message: "No saved audio recording exists for this meeting.".to_owned(),
            retryable: false,
        });
    };
    let canonical_root = state
        .paths
        .recordings_dir
        .canonicalize()
        .map_err(|err| IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Unable to access recordings folder: {err}"),
            retryable: false,
        })?;
    let target = std::path::Path::new(&raw_audio_path);
    if !target.exists() {
        return Err(IpcError {
            code: "NOT_FOUND".to_owned(),
            message: "The saved audio file could not be found on disk.".to_owned(),
            retryable: false,
        });
    }
    let canonical_target = target.canonicalize().map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to resolve audio file path: {err}"),
        retryable: false,
    })?;
    if !canonical_target.starts_with(&canonical_root) {
        return Err(IpcError {
            code: "VALIDATION_ERROR".to_owned(),
            message: "Refusing to open a path outside the recordings folder.".to_owned(),
            retryable: false,
        });
    }

    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(&canonical_target)
        .status();

    #[cfg(target_os = "linux")]
    let status = {
        let dir = canonical_target.parent().unwrap_or(&canonical_root);
        std::process::Command::new("xdg-open").arg(dir).status()
    };

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let status: std::io::Result<std::process::ExitStatus> = Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "opening folders is not supported on this OS",
    ));

    match status {
        Ok(exit) if exit.success() => Ok(OpenedResponse { opened: true }),
        Ok(exit) => Err(IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("File manager exited with status {exit}."),
            retryable: false,
        }),
        Err(err) => Err(IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Unable to open recordings folder: {err}"),
            retryable: false,
        }),
    }
}
