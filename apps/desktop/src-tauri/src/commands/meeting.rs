use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use khairn_audio::{
    safe_recording_path, start_live_capture, WavRecordingWriter, WavReplayAudioAdapter,
};
use khairn_domain::{
    AudioCapturePort, AudioFrame, CaptureMode, ContextCardRepository, EnhancedBlock, Meeting,
    MeetingId, MeetingRepository, MeetingState, MeetingSummary, SettingsRepository, ShorthandBlock,
    Speaker, SttEngine, TranscriptSegment,
};
use khairn_inference::resolve_embedding_engine;
use khairn_rag::ContextCardGate;
use khairn_stt::{discover_whisper_runtime, TranscriptStabilizer, VadGate, WhisperCppEngine};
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedResponse {
    pub opened: bool,
}

const LIVE_MIN_FLUSH_SAMPLES: usize = 4_000;
const LIVE_MAX_BUFFER_SAMPLES: usize = 40_000;
const LIVE_SILENCE_HANGOVER_MS: i64 = 600;

struct SpeakerPcmBuffer {
    speaker: Speaker,
    sample_rate_hz: u32,
    start_ms: i64,
    last_speech_ms: i64,
    samples: Vec<f32>,
}

impl SpeakerPcmBuffer {
    fn new(speaker: Speaker) -> Self {
        Self {
            speaker,
            sample_rate_hz: 16_000,
            start_ms: 0,
            last_speech_ms: 0,
            samples: Vec::new(),
        }
    }

    fn take_frame(&mut self) -> Option<AudioFrame> {
        if self.samples.len() < LIVE_MIN_FLUSH_SAMPLES {
            self.samples.clear();
            return None;
        }
        let samples = std::mem::take(&mut self.samples);
        Some(AudioFrame {
            speaker: self.speaker,
            sample_rate_hz: self.sample_rate_hz,
            start_ms: self.start_ms,
            samples,
        })
    }

    fn ingest(&mut self, frame: &AudioFrame, is_speech: bool) -> Option<AudioFrame> {
        if is_speech {
            if self.samples.is_empty() {
                self.start_ms = frame.start_ms;
                self.sample_rate_hz = frame.sample_rate_hz;
            }
            self.last_speech_ms = frame.start_ms;
            self.samples.extend_from_slice(&frame.samples);
            if self.samples.len() >= LIVE_MAX_BUFFER_SAMPLES {
                return self.take_frame();
            }
            return None;
        }
        if !self.samples.is_empty()
            && frame.start_ms.saturating_sub(self.last_speech_ms) >= LIVE_SILENCE_HANGOVER_MS
        {
            return self.take_frame();
        }
        None
    }
}

fn parse_meeting_id(raw: &str) -> Result<MeetingId, IpcError> {
    MeetingId::try_from_str(raw).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })
}

/// Returns a real local STT engine when installed. Never falls back to mock
/// demo transcripts during live microphone or system-audio capture.
fn resolve_live_stt_engine(models_dir: &std::path::Path) -> Option<Box<dyn SttEngine>> {
    let cfg = discover_whisper_runtime(models_dir)?;
    let engine = WhisperCppEngine::new(cfg.binary_path, cfg.model_path).ok()?;
    Some(Box::new(engine))
}

fn commit_live_buffer(
    stt: &dyn SttEngine,
    frame: &AudioFrame,
    meeting_id: &MeetingId,
    db: &khairn_storage::StorageDb,
    app: &AppHandle,
    gate: &mut ContextCardGate,
    embedder: Option<&dyn khairn_domain::EmbeddingEngine>,
) {
    match stt.transcribe_frame(meeting_id, frame) {
        Ok(Some(seg)) if !seg.text.trim().is_empty() => {
            if let Err(err) = db.append_segment(&seg) {
                tracing::warn!("failed persisting live segment: {err}");
                return;
            }
            emit_transcript_segment(app, meeting_id.clone(), seg);
            if let Some(emb) = embedder {
                if let Ok(segs) = db.list_segments(meeting_id) {
                    if let Ok(Some(card)) =
                        gate.evaluate_window(meeting_id, &segs, now_ms(), db, emb)
                    {
                        if db.save_context_card(&card).is_ok() {
                            emit_context_card(app, meeting_id.clone(), card);
                        }
                    }
                }
            }
        }
        Ok(_) => {}
        Err(err) => {
            tracing::warn!("local whisper transcription failed: {err}");
        }
    }
}

fn format_title_with_app(title: &str, detected_app: Option<&str>) -> String {
    let clean = title.trim();
    if let Some(app_name) = detected_app.map(str::trim).filter(|s| !s.is_empty()) {
        if !clean.to_lowercase().contains(&app_name.to_lowercase()) {
            return format!("{clean} · {app_name}");
        }
    }
    clean.to_owned()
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
            let live_stt = resolve_live_stt_engine(&worker_models_dir);
            if live_stt.is_none() {
                tracing::info!(
                    "no local whisper model installed; recording audio without live transcription"
                );
            }
            let vad = VadGate::default();
            let mut self_buf = SpeakerPcmBuffer::new(Speaker::SelfUser);
            let mut remote_buf = SpeakerPcmBuffer::new(Speaker::RemoteParticipants);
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
                    if let Some(ref stt) = live_stt {
                        let is_speech = vad.is_speech(&frame.samples);
                        let ready_frame = match frame.speaker {
                            Speaker::SelfUser => self_buf.ingest(&frame, is_speech),
                            Speaker::RemoteParticipants => remote_buf.ingest(&frame, is_speech),
                        };
                        if let Some(buf_frame) = ready_frame {
                            commit_live_buffer(
                                stt.as_ref(),
                                &buf_frame,
                                &worker_meeting_id,
                                &worker_db,
                                &worker_app,
                                &mut gate,
                                embedder.as_deref(),
                            );
                        }
                    }
                }
                if !drained {
                    thread::sleep(Duration::from_millis(20));
                }
            }

            if let Some(ref stt) = live_stt {
                for buf_frame in [self_buf.take_frame(), remote_buf.take_frame()]
                    .into_iter()
                    .flatten()
                {
                    commit_live_buffer(
                        stt.as_ref(),
                        &buf_frame,
                        &worker_meeting_id,
                        &worker_db,
                        &worker_app,
                        &mut gate,
                        embedder.as_deref(),
                    );
                }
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
