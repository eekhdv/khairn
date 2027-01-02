use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use khairn_audio::{start_live_capture_with_options, WavRecordingWriter};
use khairn_domain::{
    AudioCapturePort, AudioFrame, CaptureMode, ContextCardRepository, MeetingId, MeetingRepository,
    RecordingTrigger, Speaker, SttEngine, TranscriptSegment, UserSettings,
};
use khairn_inference::resolve_embedding_engine_with_models_dir;
use khairn_rag::ContextCardGate;
use khairn_stt::{
    discover_parakeet_runtime, discover_tinyasr_runtime, discover_whisper_runtime_for_profile,
    ParakeetSttEngine, TinyAsrSttEngine, WhisperCppEngine,
};
use tauri::AppHandle;

use crate::app_state::{ActiveRecordingSession, RecordingControl};
use crate::commands::notes::run_summary_and_queued_export;
use crate::events::{emit_audio_levels, emit_context_card, emit_transcript_segment};

use super::diarizer_worker::{spawn_diarizer_worker, DiarizerWorkerMsg};
use super::now_ms;
use super::stt_prompt::{append_rolling_prompt, build_stt_context_prompt};
use super::utterance_buffer::{push_remote_pcm_ring, slice_remote_pcm, SpeakerUtteranceBuffer};

/// Determines which local STT backend matches Option A (`ADR-0009`) for the active profile.
pub fn resolve_live_stt_kind(
    models_dir: &Path,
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

fn resolve_live_stt_engine(
    models_dir: &Path,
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

enum SttWorkerMsg {
    Frame(AudioFrame),
    PauseBoundary,
}

struct LiveCommitContext<'a> {
    meeting_id: &'a MeetingId,
    db: &'a khairn_storage::StorageDb,
    app: &'a AppHandle,
    gate: &'a mut ContextCardGate,
    embedder: Option<&'a dyn khairn_domain::EmbeddingEngine>,
    rolling_prompt: &'a mut String,
    diarizer_tx: Option<&'a mpsc::SyncSender<DiarizerWorkerMsg>>,
    remote_pcm_ring: &'a mut VecDeque<(i64, Vec<f32>)>,
}

fn handle_emitted_segment(mut seg: TranscriptSegment, ctx: &mut LiveCommitContext<'_>) -> bool {
    if seg.speaker == Speaker::SelfUser {
        seg.speaker_id = None;
        seg.speaker_label = Some("You".to_owned());
    }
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
    emit_transcript_segment(ctx.app, ctx.meeting_id.clone(), seg.clone());

    if seg.speaker == Speaker::RemoteParticipants {
        if let Some(dtx) = ctx.diarizer_tx {
            let remote_pcm = slice_remote_pcm(ctx.remote_pcm_ring, seg.start_ms, seg.end_ms);
            if let Err(err) = dtx.try_send(DiarizerWorkerMsg::AssignSegment {
                segment: seg,
                remote_pcm,
            }) {
                tracing::warn!(
                    "diarizer queue full or closed; skipping speaker attribution: {err}"
                );
            }
        }
    }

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

pub struct LiveRecordingWorkerArgs {
    pub app: AppHandle,
    pub db: khairn_storage::StorageDb,
    pub meeting_id: MeetingId,
    pub meeting_title: String,
    pub attendees: Vec<String>,
    pub models_dir: PathBuf,
    pub data_dir: PathBuf,
    pub summarizing: Arc<std::sync::Mutex<std::collections::HashSet<MeetingId>>>,
    pub queued_exports: Arc<std::sync::Mutex<std::collections::HashSet<MeetingId>>>,
    pub settings: UserSettings,
    pub capture_mode: CaptureMode,
    pub adapter: Box<dyn AudioCapturePort>,
    pub writer: Option<WavRecordingWriter>,
    pub staged_audio_path: Option<PathBuf>,
    pub trigger_source: RecordingTrigger,
    pub detected_app: Option<String>,
}

fn seg_elapsed_ms(mic_s: u64, rem_s: u64, started: Instant) -> i64 {
    let max_samples = mic_s.max(rem_s);
    if max_samples > 0 {
        i64::try_from(max_samples * 1_000 / 16_000).unwrap_or(0)
    } else {
        i64::try_from(started.elapsed().as_millis()).unwrap_or(0)
    }
}

fn record_frame_samples(frame: &AudioFrame, mic_samples: &mut u64, remote_samples: &mut u64) {
    match frame.speaker {
        Speaker::SelfUser => {
            *mic_samples = mic_samples.saturating_add(frame.samples.len() as u64);
        }
        Speaker::RemoteParticipants => {
            *remote_samples = remote_samples.saturating_add(frame.samples.len() as u64);
        }
    }
}

/// Spawns decoupled audio-drain, live-STT, and background speaker-diarization threads.
pub fn spawn_live_recording_worker(args: LiveRecordingWorkerArgs) -> ActiveRecordingSession {
    let stop_flag = Arc::new(AtomicBool::new(false));
    let worker_stop = Arc::clone(&stop_flag);
    let is_paused = Arc::new(AtomicBool::new(false));
    let worker_is_paused = Arc::clone(&is_paused);
    let active_elapsed_ms = Arc::new(AtomicI64::new(0));
    let worker_active_elapsed = Arc::clone(&active_elapsed_ms);
    let (pause_cmd_tx, pause_cmd_rx) = mpsc::channel::<RecordingControl>();
    let summarize_on_finish = Arc::new(AtomicBool::new(false));
    let worker_summarize = Arc::clone(&summarize_on_finish);
    let (audio_stopped_tx, audio_stopped_rx) = mpsc::channel::<()>();

    let meeting_id = args.meeting_id.clone();
    let staged_audio_path = args.staged_audio_path.clone();
    let trigger_source = args.trigger_source;
    let detected_app = args.detected_app.clone();

    thread::spawn(move || {
        let live_stt = resolve_live_stt_engine(
            &args.models_dir,
            args.settings.active_profile,
            &args.settings.stt_language,
        );
        let (stt_tx, stt_handle) = if let Some(stt) = live_stt {
            let (tx, rx) = mpsc::channel::<SttWorkerMsg>();
            let stt_app = args.app.clone();
            let stt_db = args.db.clone();
            let stt_mid = args.meeting_id.clone();
            let stt_title = args.meeting_title.clone();
            let stt_attendees = args.attendees.clone();
            let stt_settings = args.settings.clone();
            let stt_models_dir = args.models_dir.clone();

            let jh = thread::spawn(move || {
                let (diarizer_tx, diarizer_handle) = spawn_diarizer_worker(
                    stt_settings.diarization_enabled,
                    stt_models_dir.clone(),
                    stt_mid.clone(),
                    stt_db.clone(),
                    stt_app.clone(),
                );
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
                if let Some(seed) = build_stt_context_prompt(&stt_title, &stt_attendees, "") {
                    if let Some(ref mut s) = self_stream {
                        s.set_prompt(Some(&seed));
                    }
                    if let Some(ref mut s) = remote_stream {
                        s.set_prompt(Some(&seed));
                    }
                }
                let mut gate = ContextCardGate::default();
                let embedder =
                    resolve_embedding_engine_with_models_dir(&stt_settings, &stt_models_dir, None)
                        .ok();
                let mut remote_pcm_ring: VecDeque<(i64, Vec<f32>)> = VecDeque::new();
                let mut rolling_prompt = String::new();

                let mut commit_ctx = LiveCommitContext {
                    meeting_id: &stt_mid,
                    db: &stt_db,
                    app: &stt_app,
                    gate: &mut gate,
                    embedder: embedder.as_deref(),
                    rolling_prompt: &mut rolling_prompt,
                    diarizer_tx: diarizer_tx.as_ref(),
                    remote_pcm_ring: &mut remote_pcm_ring,
                };

                while let Ok(msg) = rx.recv() {
                    match msg {
                        SttWorkerMsg::PauseBoundary => {
                            for stream in [self_stream.as_mut(), remote_stream.as_mut()]
                                .into_iter()
                                .flatten()
                            {
                                if let Ok(segments) = stream.finish(&stt_mid) {
                                    for seg in segments {
                                        let _ = handle_emitted_segment(seg, &mut commit_ctx);
                                    }
                                }
                            }
                            for buf_frame in
                                [self_buf.take_frame(false), remote_buf.take_frame(false)]
                                    .into_iter()
                                    .flatten()
                            {
                                commit_live_buffer(stt.as_ref(), &buf_frame, &mut commit_ctx);
                            }
                            commit_ctx.remote_pcm_ring.clear();
                            if let Some(dtx) = commit_ctx.diarizer_tx {
                                let _ = dtx.try_send(DiarizerWorkerMsg::PauseBoundary);
                            }
                            self_stream = stt
                                .start_streaming_session(Speaker::SelfUser)
                                .ok()
                                .flatten();
                            remote_stream = stt
                                .start_streaming_session(Speaker::RemoteParticipants)
                                .ok()
                                .flatten();
                            let next_ctx = build_stt_context_prompt(
                                &stt_title,
                                &stt_attendees,
                                commit_ctx.rolling_prompt,
                            );
                            if let Some(ref mut s) = self_stream {
                                s.set_prompt(next_ctx.as_deref());
                            }
                            if let Some(ref mut s) = remote_stream {
                                s.set_prompt(next_ctx.as_deref());
                            }
                        }
                        SttWorkerMsg::Frame(frame) => {
                            push_remote_pcm_ring(commit_ctx.remote_pcm_ring, &frame);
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
                                                &stt_attendees,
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

                // Close diarizer channel and drain all pending speaker assignments before summary runs.
                drop(diarizer_tx);
                if let Some(djh) = diarizer_handle {
                    let _ = djh.join();
                }
            });
            (Some(tx), Some(jh))
        } else {
            tracing::info!(
                "no local speech model installed; recording audio without live transcription"
            );
            (None, None)
        };

        let mut writer = args.writer;
        let mut active_adapter: Option<Box<dyn AudioCapturePort>> = Some(args.adapter);
        let mut active_base_ms: i64 = 0;
        let mut mic_seg_samples: u64 = 0;
        let mut remote_seg_samples: u64 = 0;
        let mut segment_started = Instant::now();
        let mut last_level_emit = Instant::now();

        while !worker_stop.load(Ordering::Acquire) {
            while let Ok(ctrl) = pause_cmd_rx.try_recv() {
                match ctrl {
                    RecordingControl::Pause(reply) => {
                        if let Some(mut ad) = active_adapter.take() {
                            while let Ok(Some(mut frame)) = ad.next_frame() {
                                record_frame_samples(
                                    &frame,
                                    &mut mic_seg_samples,
                                    &mut remote_seg_samples,
                                );
                                frame.start_ms = active_base_ms.saturating_add(frame.start_ms);
                                if let Some(ref mut wav) = writer {
                                    let _ = wav.write_frame(&frame);
                                }
                                if let Some(ref tx) = stt_tx {
                                    let _ = tx.send(SttWorkerMsg::Frame(frame));
                                }
                            }
                            drop(ad);
                            let seg_ms = seg_elapsed_ms(
                                mic_seg_samples,
                                remote_seg_samples,
                                segment_started,
                            );
                            active_base_ms = active_base_ms.saturating_add(seg_ms);
                            mic_seg_samples = 0;
                            remote_seg_samples = 0;
                            if let Some(ref mut wav) = writer {
                                if let Err(err) = wav.flush_segment_boundary() {
                                    tracing::warn!("failed flushing wav pause boundary: {err}");
                                }
                            }
                            if let Some(ref tx) = stt_tx {
                                let _ = tx.send(SttWorkerMsg::PauseBoundary);
                            }
                            worker_is_paused.store(true, Ordering::Release);
                            worker_active_elapsed.store(active_base_ms, Ordering::Release);
                            emit_audio_levels(
                                &args.app,
                                args.meeting_id.clone(),
                                khairn_domain::AudioLevels {
                                    mic_rms: 0.0,
                                    system_rms: 0.0,
                                    echo_risk: false,
                                },
                            );
                        }
                        let _ = reply.send(Ok(active_base_ms));
                    }
                    RecordingControl::Resume(reply) => {
                        if active_adapter.is_some() {
                            let _ = reply.send(Ok(active_base_ms));
                        } else {
                            match start_live_capture_with_options(
                                args.capture_mode,
                                args.settings.follow_device_switches,
                            ) {
                                Ok(new_ad) => {
                                    active_adapter = Some(new_ad);
                                    mic_seg_samples = 0;
                                    remote_seg_samples = 0;
                                    segment_started = Instant::now();
                                    worker_is_paused.store(false, Ordering::Release);
                                    worker_active_elapsed.store(active_base_ms, Ordering::Release);
                                    let _ = reply.send(Ok(active_base_ms));
                                }
                                Err(err) => {
                                    let _ = reply.send(Err(err.to_string()));
                                }
                            }
                        }
                    }
                }
            }

            if let Some(ref mut ad) = active_adapter {
                let mut drained = false;
                while let Ok(Some(mut frame)) = ad.next_frame() {
                    drained = true;
                    record_frame_samples(&frame, &mut mic_seg_samples, &mut remote_seg_samples);
                    frame.start_ms = active_base_ms.saturating_add(frame.start_ms);
                    if let Some(ref mut wav) = writer {
                        if let Err(err) = wav.write_frame(&frame) {
                            tracing::warn!("failed writing live audio frame to wav: {err}");
                        }
                    }
                    if last_level_emit.elapsed() >= Duration::from_millis(80) {
                        let cur_elapsed = active_base_ms.saturating_add(seg_elapsed_ms(
                            mic_seg_samples,
                            remote_seg_samples,
                            segment_started,
                        ));
                        worker_active_elapsed.store(cur_elapsed, Ordering::Release);
                        emit_audio_levels(&args.app, args.meeting_id.clone(), ad.levels());
                        last_level_emit = Instant::now();
                    }
                    if let Some(ref tx) = stt_tx {
                        let _ = tx.send(SttWorkerMsg::Frame(frame));
                    }
                }
                let cur_elapsed = active_base_ms.saturating_add(seg_elapsed_ms(
                    mic_seg_samples,
                    remote_seg_samples,
                    segment_started,
                ));
                worker_active_elapsed.store(cur_elapsed, Ordering::Release);
                if !drained {
                    thread::sleep(Duration::from_millis(12));
                }
            } else {
                thread::sleep(Duration::from_millis(25));
            }
        }

        // Drain any final queued frames before closing the STT channel and WAV file.
        if let Some(mut ad) = active_adapter.take() {
            while let Ok(Some(mut frame)) = ad.next_frame() {
                record_frame_samples(&frame, &mut mic_seg_samples, &mut remote_seg_samples);
                frame.start_ms = active_base_ms.saturating_add(frame.start_ms);
                if let Some(ref mut wav) = writer {
                    let _ = wav.write_frame(&frame);
                }
                if let Some(ref tx) = stt_tx {
                    let _ = tx.send(SttWorkerMsg::Frame(frame));
                }
            }
            let seg_ms = seg_elapsed_ms(mic_seg_samples, remote_seg_samples, segment_started);
            active_base_ms = active_base_ms.saturating_add(seg_ms);
            worker_active_elapsed.store(active_base_ms, Ordering::Release);
            drop(ad);
        }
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
                args.app,
                args.db,
                args.models_dir,
                args.data_dir,
                args.summarizing,
                args.queued_exports,
                args.meeting_id,
            );
        }
    });

    ActiveRecordingSession {
        meeting_id,
        stop_flag,
        is_paused,
        active_elapsed_ms,
        pause_cmd_tx,
        summarize_on_finish,
        audio_stopped_rx: Some(audio_stopped_rx),
        staged_audio_path,
        trigger_source,
        detected_app,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
