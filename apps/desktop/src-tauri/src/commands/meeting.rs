use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use khairn_audio::{
    safe_recording_path, start_live_capture, WavRecordingWriter, WavReplayAudioAdapter,
};
use khairn_domain::{
    AudioCapturePort, CaptureMode, ContextCardRepository, EnhancedBlock, Meeting, MeetingId,
    MeetingRepository, MeetingState, MeetingSummary, SettingsRepository, ShorthandBlock, SttEngine,
    TranscriptSegment,
};
use khairn_inference::resolve_embedding_engine;
use khairn_rag::ContextCardGate;
use khairn_stt::{
    discover_whisper_runtime, MockSttEngine, TranscriptStabilizer, VadGate, WhisperCppEngine,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::{ActiveRecordingSession, AppState};
use crate::events::{
    emit_audio_levels, emit_context_card, emit_meeting_state, emit_transcript_segment,
};
use crate::ipc_error::IpcError;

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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingDetailPayload {
    pub meeting: Meeting,
    pub segments: Vec<TranscriptSegment>,
    pub shorthand: Vec<ShorthandBlock>,
    pub enhanced: Vec<EnhancedBlock>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedResponse {
    pub deleted: bool,
}

fn parse_meeting_id(raw: &str) -> Result<MeetingId, IpcError> {
    MeetingId::try_from_str(raw).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })
}

fn resolve_stt_engine(models_dir: &std::path::Path) -> Box<dyn SttEngine> {
    if let Some(cfg) = discover_whisper_runtime(models_dir) {
        if let Ok(engine) = WhisperCppEngine::new(cfg.binary_path, cfg.model_path) {
            return Box::new(engine);
        }
    }
    Box::new(MockSttEngine::new())
}

#[tauri::command]
pub fn meeting_start(
    app: AppHandle,
    state: State<'_, AppState>,
    input: StartMeetingInput,
) -> Result<MeetingSummary, IpcError> {
    state.stop_active_recording(None);

    let settings = state.db.get_settings()?;
    let title = input.title.as_deref().unwrap_or("Untitled Meeting");

    // Start live OS audio before creating the DB row so device/permission failures
    // never leave orphan meetings behind.
    let live_adapter = if input.capture_mode == CaptureMode::Replay {
        None
    } else {
        Some(start_live_capture(input.capture_mode)?)
    };

    let mut meeting = state.db.create_meeting(
        title,
        input.capture_mode,
        now_ms(),
        settings.active_profile.as_str(),
        None,
    )?;

    let mut seg_count = 0u64;

    let mut writer = if settings.retain_audio_by_default {
        match safe_recording_path(&state.paths.recordings_dir, &meeting.id)
            .and_then(|path| WavRecordingWriter::create(&path, 16_000).map(|w| (path, w)))
        {
            Ok((path, w)) => {
                let path_str = path.to_string_lossy().into_owned();
                if let Err(err) = state.db.set_meeting_audio_path(&meeting.id, &path_str) {
                    tracing::warn!("unable to persist meeting audio path: {err}");
                } else {
                    meeting.audio_path = Some(path_str);
                }
                Some(w)
            }
            Err(err) => {
                tracing::warn!("unable to initialize local recording writer: {err}");
                None
            }
        }
    } else {
        None
    };

    if let Some(mut adapter) = live_adapter {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop_flag);
        let worker_app = app.clone();
        let worker_db = state.db.clone();
        let worker_meeting_id = meeting.id.clone();
        let worker_models_dir = state.paths.models_dir.clone();
        let worker_settings = settings.clone();

        let handle = thread::spawn(move || {
            let stt = resolve_stt_engine(&worker_models_dir);
            let mut stabilizer = TranscriptStabilizer::new(VadGate::default(), 600, 8_000);
            let mut gate = ContextCardGate::default();
            let embedder = resolve_embedding_engine(&worker_settings).ok();
            let mut last_level_emit = Instant::now();

            while !worker_stop.load(Ordering::Acquire) {
                let mut drained = false;
                while let Ok(Some(frame)) = adapter.next_frame() {
                    drained = true;
                    if let Some(ref mut wav) = writer {
                        if let Err(err) = wav.write_frame(&frame) {
                            tracing::warn!("failed writing live audio frame to wav: {err}");
                        }
                    }
                    if last_level_emit.elapsed() >= Duration::from_millis(100) {
                        emit_audio_levels(&worker_app, worker_meeting_id.clone(), adapter.levels());
                        last_level_emit = Instant::now();
                    }
                    if let Ok(Some(hyp)) = stt.transcribe_frame(&worker_meeting_id, &frame) {
                        let mut committed_any = false;
                        for seg in stabilizer.ingest(
                            &worker_meeting_id,
                            frame.speaker,
                            frame.start_ms,
                            &frame.samples,
                            &hyp.text,
                        ) {
                            if seg.is_final {
                                if let Err(err) = worker_db.append_segment(&seg) {
                                    tracing::warn!("failed persisting live segment: {err}");
                                } else {
                                    committed_any = true;
                                }
                            }
                            emit_transcript_segment(&worker_app, worker_meeting_id.clone(), seg);
                        }
                        if committed_any {
                            if let Some(ref emb) = embedder {
                                if let Ok(segs) = worker_db.list_segments(&worker_meeting_id) {
                                    if let Ok(Some(card)) = gate.evaluate_window(
                                        &worker_meeting_id,
                                        &segs,
                                        now_ms(),
                                        &worker_db,
                                        emb.as_ref(),
                                    ) {
                                        if worker_db.save_context_card(&card).is_ok() {
                                            emit_context_card(
                                                &worker_app,
                                                worker_meeting_id.clone(),
                                                card,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if !drained {
                    thread::sleep(Duration::from_millis(20));
                }
            }

            for committed in stabilizer.flush(&worker_meeting_id) {
                if let Err(err) = worker_db.append_segment(&committed) {
                    tracing::warn!("failed flushing final segment: {err}");
                }
                emit_transcript_segment(&worker_app, worker_meeting_id.clone(), committed);
            }
            if let Some(wav) = writer {
                if let Err(err) = wav.finish() {
                    tracing::warn!("failed finalizing live wav recording: {err}");
                }
            }
            drop(adapter);
        });

        if let Ok(mut slot) = state.active_recording.lock() {
            *slot = Some(ActiveRecordingSession {
                meeting_id: meeting.id.clone(),
                stop_flag,
                join_handle: Some(handle),
            });
        }
    } else if input.capture_mode == CaptureMode::Replay {
        let mut replay = WavReplayAudioAdapter::synthetic_demo();
        let mut stabilizer = TranscriptStabilizer::new(VadGate::default(), 600, 8_000);
        while let Ok(Some(frame)) = replay.next_frame() {
            emit_audio_levels(&app, meeting.id.clone(), replay.levels());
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
                    emit_transcript_segment(&app, meeting.id.clone(), seg);
                }
            }
        }
        for committed in stabilizer.flush(&meeting.id) {
            state.db.append_segment(&committed)?;
            emit_transcript_segment(&app, meeting.id.clone(), committed);
        }
        if let Some(wav) = writer {
            if let Err(err) = wav.finish() {
                tracing::warn!("failed finalizing local wav recording: {err}");
            }
        }
        let segments = state.db.list_segments(&meeting.id)?;
        seg_count = u64::try_from(segments.len()).unwrap_or(0);
        if let Ok(embedder) = resolve_embedding_engine(&settings) {
            let mut gate = ContextCardGate::default();
            if let Ok(Some(card)) = gate.evaluate_window(
                &meeting.id,
                &segments,
                now_ms(),
                &state.db,
                embedder.as_ref(),
            ) {
                if state.db.save_context_card(&card).is_ok() {
                    emit_context_card(&app, meeting.id.clone(), card);
                }
            }
        }
    }

    emit_meeting_state(&app, meeting.id.clone(), MeetingState::Recording, 0);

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
    app: AppHandle,
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<MeetingSummary, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    state.stop_active_recording(Some(&id));
    let ended_ms = now_ms();
    let meeting = state.db.stop_meeting(&id, ended_ms)?;
    let seg_count = u64::try_from(state.db.list_segments(&id)?.len()).unwrap_or(0);
    let sh_count = u64::try_from(state.db.list_shorthand(&id)?.len()).unwrap_or(0);
    emit_meeting_state(
        &app,
        meeting.id.clone(),
        MeetingState::Stopped,
        ended_ms.saturating_sub(meeting.started_at_ms),
    );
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
pub fn meeting_get(
    state: State<'_, AppState>,
    input: MeetingIdInput,
) -> Result<MeetingDetailPayload, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    let meeting = state.db.get_meeting(&id)?;
    let segments = state.db.list_segments(&id)?;
    let shorthand = state.db.list_shorthand(&id)?;
    let enhanced = state.db.list_enhanced_blocks(&id)?;
    Ok(MeetingDetailPayload {
        meeting,
        segments,
        shorthand,
        enhanced,
    })
}

#[tauri::command]
pub fn meeting_delete(
    state: State<'_, AppState>,
    input: DeleteMeetingInput,
) -> Result<DeletedResponse, IpcError> {
    let id = parse_meeting_id(&input.meeting_id)?;
    state.stop_active_recording(Some(&id));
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
