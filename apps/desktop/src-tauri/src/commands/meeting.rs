use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use khairn_audio::{
    promote_staged_recording, remove_staged_recording_safely, safe_staging_recording_path,
    start_live_capture_with_options, WavRecordingWriter, WavReplayAudioAdapter,
};
use khairn_domain::{
    AudioCapturePort, AudioFrame, CaptureMode, ContextCardRepository, DetectedCall, EnhancedBlock,
    Meeting, MeetingId, MeetingRepository, MeetingState, MeetingSummary, RecordingTrigger,
    SettingsRepository, ShorthandBlock, Speaker, SttEngine, TranscriptSegment,
};
use khairn_inference::resolve_embedding_engine_with_models_dir;
use khairn_rag::ContextCardGate;
use khairn_stt::{
    discover_parakeet_runtime, discover_tinyasr_runtime, discover_whisper_runtime_for_profile,
    ParakeetSttEngine, TinyAsrSttEngine, TranscriptStabilizer, VadGate, WhisperCppEngine,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::app_state::{ActiveRecordingSession, AppState};
use crate::call_toast_window::hide_call_toast_window;
use crate::commands::notes::run_summary_and_queued_export;
use crate::events::{
    emit_audio_levels, emit_auto_record_state, emit_context_card, emit_meeting_state,
    emit_meeting_summary, emit_transcript_segment,
};
use crate::ipc_error::IpcError;
use crate::quick_notes_window::{
    close_quick_notes_window, open_or_focus_quick_notes_window, QUICK_NOTES_WINDOW_LABEL,
};
use crate::tray::sync_tray_state;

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

const PRE_ROLL_SAMPLES: usize = 4_800; // 300ms @ 16 kHz
const LIVE_MIN_FLUSH_SAMPLES: usize = 4_000; // 250ms @ 16 kHz
const LIVE_SOFT_SPLIT_SAMPLES: usize = 128_000; // 8s @ 16 kHz (split at quiet dip)
const LIVE_MAX_BUFFER_SAMPLES: usize = 224_000; // 14s @ 16 kHz hard cap
const LIVE_OVERLAP_SAMPLES: usize = 4_800; // 300ms overlap on hard cap split
const LIVE_DIP_SILENCE_MS: i64 = 180; // brief gap between words after >= 8s
const LIVE_SILENCE_HANGOVER_MS: i64 = 1_000; // preserve natural thinking pauses
const VAD_ONSET_RMS: f32 = 0.0055;
const VAD_RELEASE_RMS: f32 = 0.0035;

/// Buffers conversational utterances per speaker with a warm 300ms pre-roll ring buffer,
/// hysteresis VAD gating, natural 1s thinking-pause hangover, and 8s-14s energy-dip splitting
/// so sentences stay intact and word boundaries are never clipped.
struct SpeakerUtteranceBuffer {
    speaker: Speaker,
    sample_rate_hz: u32,
    in_speech: bool,
    start_ms: i64,
    last_speech_ms: i64,
    pre_roll: VecDeque<f32>,
    samples: Vec<f32>,
}

impl SpeakerUtteranceBuffer {
    fn new(speaker: Speaker) -> Self {
        Self {
            speaker,
            sample_rate_hz: 16_000,
            in_speech: false,
            start_ms: 0,
            last_speech_ms: 0,
            pre_roll: VecDeque::with_capacity(PRE_ROLL_SAMPLES),
            samples: Vec::new(),
        }
    }

    fn push_pre_roll(&mut self, incoming: &[f32]) {
        for &s in incoming {
            if self.pre_roll.len() >= PRE_ROLL_SAMPLES {
                let _ = self.pre_roll.pop_front();
            }
            self.pre_roll.push_back(s);
        }
    }

    fn seed_pre_roll_from_tail(&mut self, flushed: &[f32]) {
        self.pre_roll.clear();
        let start = flushed.len().saturating_sub(PRE_ROLL_SAMPLES);
        for &s in &flushed[start..] {
            self.pre_roll.push_back(s);
        }
    }

    fn take_frame(&mut self, keep_overlap: bool) -> Option<AudioFrame> {
        if self.samples.len() < LIVE_MIN_FLUSH_SAMPLES {
            let leftover = std::mem::take(&mut self.samples);
            self.seed_pre_roll_from_tail(&leftover);
            self.in_speech = false;
            return None;
        }
        let samples = std::mem::take(&mut self.samples);
        let frame_start = self.start_ms;
        if keep_overlap && samples.len() > LIVE_OVERLAP_SAMPLES {
            let tail = &samples[samples.len() - LIVE_OVERLAP_SAMPLES..];
            self.samples.extend_from_slice(tail);
            let overlap_ms =
                i64::try_from(LIVE_OVERLAP_SAMPLES as u64 * 1000 / u64::from(self.sample_rate_hz))
                    .unwrap_or(300);
            self.start_ms = self.last_speech_ms.saturating_sub(overlap_ms);
            self.in_speech = true;
        } else {
            // Keep pre-roll warm from the flushed tail so the next sentence never clips its onset.
            self.seed_pre_roll_from_tail(&samples);
            self.in_speech = false;
        }
        Some(AudioFrame {
            speaker: self.speaker,
            sample_rate_hz: self.sample_rate_hz,
            start_ms: frame_start,
            samples,
        })
    }

    fn ingest(&mut self, frame: &AudioFrame) -> Option<AudioFrame> {
        let rms = VadGate::rms(&frame.samples);
        let active_speech = if self.in_speech {
            rms >= VAD_RELEASE_RMS
        } else {
            rms >= VAD_ONSET_RMS
        };

        if !self.in_speech {
            if active_speech {
                self.in_speech = true;
                self.sample_rate_hz = frame.sample_rate_hz.max(1);
                let pre_ms = i64::try_from(
                    self.pre_roll.len() as u64 * 1000 / u64::from(self.sample_rate_hz),
                )
                .unwrap_or(0);
                self.start_ms = frame.start_ms.saturating_sub(pre_ms);
                self.last_speech_ms = frame.start_ms;
                self.samples.extend(self.pre_roll.drain(..));
                self.samples.extend_from_slice(&frame.samples);
            } else {
                self.push_pre_roll(&frame.samples);
            }
            return None;
        }

        // Currently in an active utterance: keep trailing hangover audio too.
        self.samples.extend_from_slice(&frame.samples);
        if active_speech {
            self.last_speech_ms = frame.start_ms;
        }

        let silence_ms = frame.start_ms.saturating_sub(self.last_speech_ms);
        if self.samples.len() >= LIVE_MAX_BUFFER_SAMPLES {
            return self.take_frame(true);
        }
        if self.samples.len() >= LIVE_SOFT_SPLIT_SAMPLES
            && !active_speech
            && silence_ms >= LIVE_DIP_SILENCE_MS
        {
            return self.take_frame(false);
        }
        if !active_speech && silence_ms >= LIVE_SILENCE_HANGOVER_MS {
            return self.take_frame(false);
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

/// Determines which local STT backend matches Option A (`ADR-0009`) for the active profile.
fn resolve_live_stt_kind(
    models_dir: &std::path::Path,
    profile: khairn_domain::HardwareProfile,
) -> Option<&'static str> {
    let has_tinyasr = discover_tinyasr_runtime(models_dir).is_some();
    let has_whisper = discover_whisper_runtime_for_profile(models_dir, profile).is_some();
    let has_parakeet = discover_parakeet_runtime(models_dir).is_some();
    match profile {
        khairn_domain::HardwareProfile::Lite | khairn_domain::HardwareProfile::Balanced => {
            if has_tinyasr {
                Some("tinyasr")
            } else if has_whisper {
                Some("whisper-cpp")
            } else if has_parakeet {
                Some("parakeet-v3")
            } else {
                None
            }
        }
        khairn_domain::HardwareProfile::Pro => {
            if has_whisper {
                Some("whisper-cpp")
            } else if has_tinyasr {
                Some("tinyasr")
            } else if has_parakeet {
                Some("parakeet-v3")
            } else {
                None
            }
        }
    }
}

/// Returns a real profile-matched local STT engine when installed.
/// Option A (`ADR-0009`): Lite and Balanced prefer `tinyasr`, Pro prefers Whisper Turbo.
/// Never falls back to mock demo transcripts during live microphone or system-audio capture.
fn resolve_live_stt_engine(
    models_dir: &std::path::Path,
    profile: khairn_domain::HardwareProfile,
    language: &str,
) -> Option<Box<dyn SttEngine>> {
    match resolve_live_stt_kind(models_dir, profile)? {
        "tinyasr" => {
            let cfg = discover_tinyasr_runtime(models_dir)?;
            let engine = TinyAsrSttEngine::from_config(&cfg, 4)
                .ok()?
                .with_language(language);
            Some(Box::new(engine))
        }
        "whisper-cpp" => {
            let cfg = discover_whisper_runtime_for_profile(models_dir, profile)?;
            let engine = WhisperCppEngine::new(cfg.binary_path, cfg.model_path)
                .ok()?
                .with_language(language);
            Some(Box::new(engine))
        }
        "parakeet-v3" => {
            let cfg = discover_parakeet_runtime(models_dir)?;
            let engine = ParakeetSttEngine::new(cfg).ok()?.with_threads(4);
            Some(Box::new(engine))
        }
        _ => None,
    }
}

fn build_stt_context_prompt(title: &str, rolling_prompt: &str) -> Option<String> {
    let clean_title = title.trim();
    let use_title = !clean_title.is_empty() && clean_title != "Untitled Meeting";
    let clean_roll = rolling_prompt.trim();
    let combined = match (use_title, !clean_roll.is_empty()) {
        (true, true) => format!("{clean_title}. {clean_roll}"),
        (true, false) => clean_title.to_owned(),
        (false, true) => clean_roll.to_owned(),
        (false, false) => return None,
    };
    let char_count = combined.chars().count();
    if char_count <= 240 {
        return Some(combined);
    }
    let kept: String = combined
        .chars()
        .rev()
        .take(240)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    Some(kept.trim_start().to_owned())
}

fn append_rolling_prompt(rolling: &mut String, segment_text: &str) {
    let trimmed = segment_text.trim();
    if trimmed.is_empty() {
        return;
    }
    if !rolling.is_empty() {
        rolling.push(' ');
    }
    rolling.push_str(trimmed);
    let char_count = rolling.chars().count();
    if char_count > 180 {
        let kept: String = rolling
            .chars()
            .rev()
            .take(180)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        *rolling = kept.trim_start().to_owned();
    }
}

struct LiveCommitContext<'a> {
    meeting_id: &'a MeetingId,
    db: &'a khairn_storage::StorageDb,
    app: &'a AppHandle,
    gate: &'a mut ContextCardGate,
    embedder: Option<&'a dyn khairn_domain::EmbeddingEngine>,
    rolling_prompt: &'a mut String,
}

fn handle_emitted_segment(seg: TranscriptSegment, ctx: &mut LiveCommitContext<'_>) -> bool {
    if !seg.is_final {
        emit_transcript_segment(ctx.app, ctx.meeting_id.clone(), seg);
        return false;
    }
    if seg.text.trim().is_empty() {
        return false;
    }
    if let Err(err) = ctx.db.append_segment(&seg) {
        tracing::warn!("failed persisting live segment: {err}");
        return false;
    }
    append_rolling_prompt(ctx.rolling_prompt, &seg.text);
    emit_transcript_segment(ctx.app, ctx.meeting_id.clone(), seg);
    if let Some(emb) = ctx.embedder {
        if let Ok(segs) = ctx.db.list_segments(ctx.meeting_id) {
            if let Ok(Some(card)) =
                ctx.gate
                    .evaluate_window(ctx.meeting_id, &segs, now_ms(), ctx.db, emb)
            {
                if ctx.db.save_context_card(&card).is_ok() {
                    emit_context_card(ctx.app, ctx.meeting_id.clone(), card);
                }
            }
        }
    }
    true
}

fn commit_live_buffer(stt: &dyn SttEngine, frame: &AudioFrame, ctx: &mut LiveCommitContext<'_>) {
    let prompt_opt = (!ctx.rolling_prompt.is_empty()).then_some(ctx.rolling_prompt.as_str());
    match stt.transcribe_frame_with_prompt(ctx.meeting_id, frame, prompt_opt) {
        Ok(Some(seg)) if !seg.text.trim().is_empty() => {
            let _ = handle_emitted_segment(seg, ctx);
        }
        Ok(_) => {}
        Err(err) => {
            tracing::warn!("local stt transcription failed: {err}");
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
    let title = input.title.as_deref().unwrap_or("Untitled Meeting");
    let trigger_source = input.trigger_source.unwrap_or(RecordingTrigger::Manual);
    let detected_app = input
        .detected_app
        .clone()
        .or_else(|| detected_call.as_ref().map(|c| c.app_label.clone()));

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

    let started_ts = now_ms();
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

    if let Some(mut adapter) = live_adapter {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop_flag);
        let summarize_on_finish = Arc::new(AtomicBool::new(false));
        let worker_summarize = Arc::clone(&summarize_on_finish);
        let (audio_stopped_tx, audio_stopped_rx) = mpsc::channel::<()>();
        let worker_app = app.clone();
        let worker_db = state.db.clone();
        let worker_meeting_id = meeting.id.clone();
        let worker_meeting_title = meeting.title.clone();
        let worker_models_dir = state.paths.models_dir.clone();
        let worker_data_dir = state.paths.data_dir.clone();
        let worker_summarizing = Arc::clone(&state.summarizing_meetings);
        let worker_queued_exports = Arc::clone(&state.queued_markdown_exports);
        let worker_settings = settings.clone();

        // Decoupled threads: the audio drain thread never blocks on whisper-cli inference.
        thread::spawn(move || {
            let live_stt = resolve_live_stt_engine(
                &worker_models_dir,
                worker_settings.active_profile,
                &worker_settings.stt_language,
            );
            let (stt_tx, stt_handle) = if let Some(stt) = live_stt {
                let (tx, rx) = mpsc::channel::<AudioFrame>();
                let stt_app = worker_app.clone();
                let stt_db = worker_db.clone();
                let stt_mid = worker_meeting_id.clone();
                let stt_title = worker_meeting_title.clone();
                let stt_settings = worker_settings.clone();
                let stt_models_dir = worker_models_dir.clone();

                let jh = thread::spawn(move || {
                    let mut self_buf = SpeakerUtteranceBuffer::new(Speaker::SelfUser);
                    let mut remote_buf = SpeakerUtteranceBuffer::new(Speaker::RemoteParticipants);
                    let mut self_stream = stt
                        .start_streaming_session(Speaker::SelfUser)
                        .ok()
                        .flatten();
                    let mut remote_stream = stt
                        .start_streaming_session(Speaker::RemoteParticipants)
                        .ok()
                        .flatten();
                    if let Some(seed) = build_stt_context_prompt(&stt_title, "") {
                        if let Some(ref mut s) = self_stream {
                            s.set_prompt(Some(&seed));
                        }
                        if let Some(ref mut s) = remote_stream {
                            s.set_prompt(Some(&seed));
                        }
                    }
                    let mut gate = ContextCardGate::default();
                    let embedder = resolve_embedding_engine_with_models_dir(
                        &stt_settings,
                        &stt_models_dir,
                        None,
                    )
                    .ok();
                    let mut rolling_prompt = String::new();

                    let mut commit_ctx = LiveCommitContext {
                        meeting_id: &stt_mid,
                        db: &stt_db,
                        app: &stt_app,
                        gate: &mut gate,
                        embedder: embedder.as_deref(),
                        rolling_prompt: &mut rolling_prompt,
                    };

                    while let Ok(frame) = rx.recv() {
                        let stream_opt = match frame.speaker {
                            Speaker::SelfUser => self_stream.as_mut(),
                            Speaker::RemoteParticipants => remote_stream.as_mut(),
                        };
                        if let Some(stream) = stream_opt {
                            match stream.push_frame(&stt_mid, &frame) {
                                Ok(segments) => {
                                    let mut committed_any = false;
                                    for seg in segments {
                                        if handle_emitted_segment(seg, &mut commit_ctx) {
                                            committed_any = true;
                                        }
                                    }
                                    if committed_any {
                                        let next_ctx = build_stt_context_prompt(
                                            &stt_title,
                                            commit_ctx.rolling_prompt,
                                        );
                                        if let Some(ref mut s) = self_stream {
                                            s.set_prompt(next_ctx.as_deref());
                                        }
                                        if let Some(ref mut s) = remote_stream {
                                            s.set_prompt(next_ctx.as_deref());
                                        }
                                    }
                                }
                                Err(err) => {
                                    tracing::warn!("streaming stt frame failed: {err}");
                                }
                            }
                        } else {
                            let ready = match frame.speaker {
                                Speaker::SelfUser => self_buf.ingest(&frame),
                                Speaker::RemoteParticipants => remote_buf.ingest(&frame),
                            };
                            if let Some(buf_frame) = ready {
                                commit_live_buffer(stt.as_ref(), &buf_frame, &mut commit_ctx);
                            }
                        }
                    }

                    for stream in [self_stream.as_mut(), remote_stream.as_mut()]
                        .into_iter()
                        .flatten()
                    {
                        match stream.finish(&stt_mid) {
                            Ok(segments) => {
                                for seg in segments {
                                    let _ = handle_emitted_segment(seg, &mut commit_ctx);
                                }
                            }
                            Err(err) => {
                                tracing::warn!("streaming stt finish failed: {err}");
                            }
                        }
                    }

                    for buf_frame in [self_buf.take_frame(false), remote_buf.take_frame(false)]
                        .into_iter()
                        .flatten()
                    {
                        commit_live_buffer(stt.as_ref(), &buf_frame, &mut commit_ctx);
                    }
                });
                (Some(tx), Some(jh))
            } else {
                tracing::info!(
                    "no local speech model installed; recording audio without live transcription"
                );
                (None, None)
            };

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
                    if last_level_emit.elapsed() >= Duration::from_millis(80) {
                        emit_audio_levels(&worker_app, worker_meeting_id.clone(), adapter.levels());
                        last_level_emit = Instant::now();
                    }
                    if let Some(ref tx) = stt_tx {
                        let _ = tx.send(frame);
                    }
                }
                if !drained {
                    thread::sleep(Duration::from_millis(12));
                }
            }

            // Drain any final queued frames before closing the STT channel and WAV file.
            while let Ok(Some(frame)) = adapter.next_frame() {
                if let Some(ref mut wav) = writer {
                    let _ = wav.write_frame(&frame);
                }
                if let Some(ref tx) = stt_tx {
                    let _ = tx.send(frame);
                }
            }
            drop(adapter);
            if let Some(wav) = writer {
                if let Err(err) = wav.finish() {
                    tracing::warn!("failed finalizing live wav recording: {err}");
                }
            }
            drop(stt_tx);
            // Signal immediately so meeting_stop returns in <50ms without blocking on tail STT/LLM.
            let _ = audio_stopped_tx.send(());

            if let Some(jh) = stt_handle {
                let _ = jh.join();
            }

            if worker_summarize.load(Ordering::Acquire) {
                run_summary_and_queued_export(
                    worker_app,
                    worker_db,
                    worker_models_dir,
                    worker_data_dir,
                    worker_summarizing,
                    worker_queued_exports,
                    worker_meeting_id,
                );
            }
        });

        if let Ok(mut slot) = state.active_recording.lock() {
            *slot = Some(ActiveRecordingSession {
                meeting_id: meeting.id.clone(),
                stop_flag,
                summarize_on_finish,
                audio_stopped_rx: Some(audio_stopped_rx),
                staged_audio_path: staged_audio_path.clone(),
                trigger_source,
                detected_app: detected_app.clone(),
            });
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
    emit_meeting_state(
        app,
        meeting.id.clone(),
        MeetingState::Stopped,
        ended_ms.saturating_sub(meeting.started_at_ms),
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
            .find(|m| m.state == MeetingState::Recording)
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
    Ok(Some(MeetingDetailPayload {
        meeting,
        segments,
        shorthand,
        enhanced,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_title_and_rolling_prompt_when_built_then_skips_untitled_and_bounds_length() {
        assert_eq!(build_stt_context_prompt("Untitled Meeting", ""), None);
        assert_eq!(
            build_stt_context_prompt("SQLite migration sync", ""),
            Some("SQLite migration sync".to_owned())
        );
        assert_eq!(
            build_stt_context_prompt("Untitled Meeting", "staging deploy"),
            Some("staging deploy".to_owned())
        );
        assert_eq!(
            build_stt_context_prompt("Release prep", "staging deploy"),
            Some("Release prep. staging deploy".to_owned())
        );
        let long_roll = "a".repeat(300);
        let bounded = build_stt_context_prompt("Title", &long_roll);
        assert_eq!(bounded.as_deref().map(|s| s.chars().count()), Some(240));
    }

    #[test]
    fn given_tinyasr_files_when_resolved_then_lite_and_balanced_prefer_tinyasr() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "khairn-meeting-stt-test-{}-{unique}",
            std::process::id()
        ));
        assert!(std::fs::create_dir_all(&dir).is_ok());

        assert_eq!(
            resolve_live_stt_kind(&dir, khairn_domain::HardwareProfile::Lite),
            None
        );

        assert!(std::fs::write(dir.join(khairn_stt::TINYASR_MODEL_FILENAME), b"tzf").is_ok());
        assert!(std::fs::write(dir.join(khairn_stt::TINYASR_VAD_FILENAME), b"vad").is_ok());
        assert_eq!(
            resolve_live_stt_kind(&dir, khairn_domain::HardwareProfile::Lite),
            Some("tinyasr")
        );
        assert_eq!(
            resolve_live_stt_kind(&dir, khairn_domain::HardwareProfile::Balanced),
            Some("tinyasr")
        );
        // Pro falls back to tinyasr when no Whisper model is installed.
        assert_eq!(
            resolve_live_stt_kind(&dir, khairn_domain::HardwareProfile::Pro),
            Some("tinyasr")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
