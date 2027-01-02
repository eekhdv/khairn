use std::path::{Path, PathBuf};
use std::sync::Arc;

use khairn_domain::{
    normalize_stt_language, AudioFrame, MeetingId, SegmentId, Speaker, StreamingSttSession,
    SttEngine, SttError, TranscriptSegment,
};

use crate::vad_gate::VadGate;
use crate::whisper_cpp_adapter::normalize_pcm_for_stt;

pub const TINYASR_MODEL_FILENAME: &str = "en-ru-uk.tzf";
pub const TINYASR_VAD_FILENAME: &str = "silero_vad.onnx";
pub const TINYASR_LID_FILENAME: &str = "tinylid.bin";

/// Returns the default uncompressed model filenames expected by `tinyasr`.
pub fn default_tinyasr_files() -> (&'static str, &'static str, &'static str) {
    (
        TINYASR_MODEL_FILENAME,
        TINYASR_VAD_FILENAME,
        TINYASR_LID_FILENAME,
    )
}

/// Discovered local `tinyasr` model, Silero VAD, and optional `tinylid` paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TinyAsrRuntimeConfig {
    pub model_path: PathBuf,
    pub vad_path: PathBuf,
    pub lid_path: Option<PathBuf>,
}

fn is_regular_non_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|meta| !meta.file_type().is_symlink() && meta.is_file())
        .unwrap_or(false)
}

/// Scans `models_dir` for non-symlink `tinyasr` files (`en-ru-uk.tzf` or first sorted `*.tzf`,
/// `silero_vad.onnx`, and optional `tinylid.bin`).
pub fn discover_tinyasr_runtime(models_dir: &Path) -> Option<TinyAsrRuntimeConfig> {
    let vad_path = models_dir.join(TINYASR_VAD_FILENAME);
    if !is_regular_non_symlink(&vad_path) {
        return None;
    }

    let preferred_model = models_dir.join(TINYASR_MODEL_FILENAME);
    let model_path = if is_regular_non_symlink(&preferred_model) {
        preferred_model
    } else {
        let entries = std::fs::read_dir(models_dir).ok()?;
        let mut candidates = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !is_regular_non_symlink(&path) {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            if name.to_ascii_lowercase().ends_with(".tzf") {
                candidates.push(path);
            }
        }
        candidates.sort();
        candidates.into_iter().next()?
    };

    let lid_candidate = models_dir.join(TINYASR_LID_FILENAME);
    let lid_path = is_regular_non_symlink(&lid_candidate).then_some(lid_candidate);

    Some(TinyAsrRuntimeConfig {
        model_path,
        vad_path,
        lid_path,
    })
}

/// Formats `tinyasr::Word` slices respecting `word.join` spacing rules.
pub fn format_tinyasr_words(words: &[tinyasr::Word]) -> String {
    let mut out = String::new();
    for word in words {
        let piece = word.text.trim();
        if piece.is_empty() {
            continue;
        }
        if !out.is_empty() && !word.join {
            out.push(' ');
        }
        out.push_str(piece);
    }
    out.trim().to_owned()
}

/// Linearly resamples mono f32 PCM samples to 16 kHz for `tinyasr`.
pub fn resample_to_16khz(samples: &[f32], from_hz: u32) -> Vec<f32> {
    let target_hz = tinyasr::SAMPLE_RATE;
    if samples.is_empty() || from_hz == 0 || from_hz == target_hz {
        return samples.to_vec();
    }
    let ratio = f64::from(from_hz) / f64::from(target_hz);
    let out_len = ((samples.len() as f64) / ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = pos.floor() as usize;
        if idx + 1 >= samples.len() {
            out.push(samples[samples.len() - 1]);
        } else {
            let frac = (pos - idx as f64) as f32;
            let a = samples[idx];
            let b = samples[idx + 1];
            out.push(a + (b - a) * frac);
        }
    }
    out
}

/// In-process pure-Rust `tinyasr` speech-to-text adapter (zero external CLI, zero network).
#[derive(Clone)]
pub struct TinyAsrSttEngine {
    models: Arc<tinyasr::Models>,
    lid: Option<Arc<tinyasr::lid::Model>>,
    language: String,
    beam: usize,
}

impl std::fmt::Debug for TinyAsrSttEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TinyAsrSttEngine")
            .field("language", &self.language)
            .field("beam", &self.beam)
            .field("has_lid", &self.lid.is_some())
            .finish()
    }
}

impl TinyAsrSttEngine {
    pub fn from_config(cfg: &TinyAsrRuntimeConfig, threads: usize) -> Result<Self, SttError> {
        if !is_regular_non_symlink(&cfg.model_path) {
            return Err(SttError::Unavailable(format!(
                "tinyasr model not found: {}",
                cfg.model_path.display()
            )));
        }
        if !is_regular_non_symlink(&cfg.vad_path) {
            return Err(SttError::Unavailable(format!(
                "tinyasr VAD model not found: {}",
                cfg.vad_path.display()
            )));
        }

        let num_threads = threads.max(1);
        let mut models = tinyasr::Models::load_file(&cfg.model_path, &cfg.vad_path)
            .map_err(|err| SttError::Unavailable(format!("load tinyasr models: {err}")))?;
        models.set_threads(num_threads);

        let lid = if let Some(ref lid_path) = cfg.lid_path {
            if !is_regular_non_symlink(lid_path) {
                return Err(SttError::Unavailable(format!(
                    "tinylid model not found: {}",
                    lid_path.display()
                )));
            }
            let lid_bytes = std::fs::read(lid_path)
                .map_err(|err| SttError::Unavailable(format!("read tinylid model: {err}")))?;
            let vad_bytes = std::fs::read(&cfg.vad_path)
                .map_err(|err| SttError::Unavailable(format!("read VAD for tinylid: {err}")))?;
            let mut lid_model = tinyasr::lid::Model::from_bytes(&lid_bytes)
                .map_err(|err| SttError::Unavailable(format!("load tinylid model: {err}")))?;
            lid_model
                .set_vad(&vad_bytes)
                .map_err(|err| SttError::Unavailable(format!("attach VAD to tinylid: {err}")))?;
            lid_model.set_threads(num_threads);
            Some(Arc::new(lid_model))
        } else {
            None
        };

        Ok(Self {
            models: Arc::new(models),
            lid,
            language: "auto".to_owned(),
            beam: tinyasr::DEFAULT_BEAM,
        })
    }

    pub fn with_language(mut self, language: impl AsRef<str>) -> Self {
        self.language = normalize_stt_language(language.as_ref());
        self
    }

    pub fn with_beam(mut self, beam: usize) -> Self {
        self.beam = beam.max(1);
        self
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn detect_language(&self, samples: &[f32]) -> String {
        self.detect_language_with_prob(samples).0
    }

    /// Detects `"en"` or `"ru"` when configured for `"auto"`, returning `(code, confidence)`.
    pub fn detect_language_with_prob(&self, samples: &[f32]) -> (String, Option<f32>) {
        if self.language != "auto" {
            return (self.language.clone(), None);
        }
        if let Some(ref lid) = self.lid {
            let candidates = ["en", "ru"];
            if let Some((lang, prob)) = lid.detect(samples, &candidates) {
                return (lang, Some(prob));
            }
        }
        ("en".to_owned(), None)
    }

    /// Transcribes a frame and also returns the language selected for decoding.
    #[tracing::instrument(skip(self, frame, prompt), fields(meeting_id = %meeting_id, speaker = frame.speaker.as_str(), lang = %self.language))]
    pub fn transcribe_frame_detailed(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
        prompt: Option<&str>,
    ) -> Result<(Option<TranscriptSegment>, String), SttError> {
        if frame.samples.is_empty() {
            return Ok((None, self.language.clone()));
        }
        let resampled = resample_to_16khz(&frame.samples, frame.sample_rate_hz);
        let normalized = normalize_pcm_for_stt(&resampled);
        let lang = self.detect_language(&normalized);

        let mut transcription = tinyasr::Transcription::new(&self.models, &lang, self.beam)
            .map_err(|err| SttError::Failed(format!("init tinyasr transcription: {err}")))?;
        if let Some(ctx) = prompt.map(str::trim).filter(|s| !s.is_empty()) {
            transcription.set_context(&[(ctx, 1.5)], tinyasr::DEFAULT_CONTEXT_SCORE);
        }
        transcription.push(&normalized);
        transcription.finish();

        let mut words = Vec::new();
        for piece in transcription {
            words.extend(piece);
        }
        let text = format_tinyasr_words(&words);
        if text.is_empty() {
            return Ok((None, lang));
        }

        let duration_ms = if frame.sample_rate_hz > 0 {
            i64::try_from(frame.samples.len() as u64 * 1000 / u64::from(frame.sample_rate_hz))
                .unwrap_or(0)
        } else {
            0
        };

        Ok((
            Some(TranscriptSegment {
                id: SegmentId::new(),
                meeting_id: meeting_id.clone(),
                speaker: frame.speaker,
                text,
                start_ms: frame.start_ms,
                end_ms: frame.start_ms.saturating_add(duration_ms),
                is_final: true,
                speaker_id: None,
                speaker_label: None,
            }),
            lang,
        ))
    }
}

impl SttEngine for TinyAsrSttEngine {
    fn engine_id(&self) -> &str {
        "tinyasr"
    }

    fn transcribe_frame(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
    ) -> Result<Option<TranscriptSegment>, SttError> {
        self.transcribe_frame_with_prompt(meeting_id, frame, None)
    }

    fn transcribe_frame_with_prompt(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
        prompt: Option<&str>,
    ) -> Result<Option<TranscriptSegment>, SttError> {
        let (segment, _) = self.transcribe_frame_detailed(meeting_id, frame, prompt)?;
        Ok(segment)
    }

    fn start_streaming_session<'a>(
        &'a self,
        speaker: Speaker,
    ) -> Result<Option<Box<dyn StreamingSttSession + 'a>>, SttError> {
        Ok(Some(Box::new(TinyAsrStreamingSession::new(self, speaker)?)))
    }
}

/// Maps `tinyasr::Event` updates into Khairn partial/final `TranscriptSegment`s while keeping
/// one stable `SegmentId` across every partial update and final commit of an utterance.
#[derive(Debug, Clone)]
pub struct StreamingSegmentTracker {
    speaker: Speaker,
    base_ms: i64,
    open_segment_id: Option<SegmentId>,
    last_partial_text: String,
    last_partial_start_ms: i64,
    last_partial_end_ms: i64,
}

impl StreamingSegmentTracker {
    pub fn new(speaker: Speaker, base_ms: i64) -> Self {
        Self {
            speaker,
            base_ms,
            open_segment_id: None,
            last_partial_text: String::new(),
            last_partial_start_ms: base_ms,
            last_partial_end_ms: base_ms,
        }
    }

    pub fn set_base_ms(&mut self, base_ms: i64) {
        self.base_ms = base_ms;
    }

    fn word_span_ms(&self, words: &[tinyasr::Word]) -> (i64, i64) {
        let start_s = words.first().map(|w| w.start).unwrap_or(0.0).max(0.0);
        let end_s = words.last().map(|w| w.end).unwrap_or(start_s).max(start_s);
        let start_ms = self
            .base_ms
            .saturating_add((start_s * 1000.0).round() as i64);
        let end_ms = self.base_ms.saturating_add((end_s * 1000.0).round() as i64);
        (start_ms, end_ms.max(start_ms))
    }

    pub fn apply_events(
        &mut self,
        meeting_id: &MeetingId,
        events: Vec<tinyasr::Event>,
    ) -> Vec<TranscriptSegment> {
        let mut out = Vec::new();
        for event in events {
            match event {
                tinyasr::Event::Commit(words) => {
                    let text = format_tinyasr_words(&words);
                    if text.is_empty() {
                        continue;
                    }
                    let (start_ms, end_ms) = self.word_span_ms(&words);
                    let id = self.open_segment_id.take().unwrap_or_default();
                    self.last_partial_text.clear();
                    self.last_partial_start_ms = end_ms;
                    self.last_partial_end_ms = end_ms;
                    out.push(TranscriptSegment {
                        id,
                        meeting_id: meeting_id.clone(),
                        speaker: self.speaker,
                        text,
                        start_ms,
                        end_ms,
                        is_final: true,
                        speaker_id: None,
                        speaker_label: None,
                    });
                }
                tinyasr::Event::Partial { open, tail } => {
                    let mut combined = Vec::with_capacity(open.len() + tail.len());
                    combined.extend(open);
                    combined.extend(tail);
                    let text = format_tinyasr_words(&combined);
                    if text.is_empty() || text == self.last_partial_text {
                        continue;
                    }
                    let (start_ms, end_ms) = self.word_span_ms(&combined);
                    let id = self
                        .open_segment_id
                        .get_or_insert_with(SegmentId::new)
                        .clone();
                    self.last_partial_text = text.clone();
                    self.last_partial_start_ms = start_ms;
                    self.last_partial_end_ms = end_ms;
                    out.push(TranscriptSegment {
                        id,
                        meeting_id: meeting_id.clone(),
                        speaker: self.speaker,
                        text,
                        start_ms,
                        end_ms,
                        is_final: false,
                        speaker_id: None,
                        speaker_label: None,
                    });
                }
                tinyasr::Event::Eou { .. } | tinyasr::Event::Replace(_) => {}
            }
        }
        out
    }

    pub fn finalize_open(&mut self, meeting_id: &MeetingId) -> Option<TranscriptSegment> {
        let id = self.open_segment_id.take()?;
        let text = std::mem::take(&mut self.last_partial_text);
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        Some(TranscriptSegment {
            id,
            meeting_id: meeting_id.clone(),
            speaker: self.speaker,
            text: trimmed.to_owned(),
            start_ms: self.last_partial_start_ms,
            end_ms: self.last_partial_end_ms.max(self.last_partial_start_ms),
            is_final: true,
            speaker_id: None,
            speaker_label: None,
        })
    }
}

const AUTO_LID_MIN_VOICED_SAMPLES: usize = 8_000; // 0.5s @ 16 kHz
const AUTO_LID_MIN_BUFFER_SAMPLES: usize = 24_000; // 1.5s @ 16 kHz
const AUTO_IDLE_PRE_ROLL_SAMPLES: usize = 8_000; // 0.5s @ 16 kHz

/// Stateful per-speaker streaming session backed by `tinyasr::Session`.
pub struct TinyAsrStreamingSession<'a> {
    engine: &'a TinyAsrSttEngine,
    session: Option<tinyasr::Session<'a>>,
    tracker: StreamingSegmentTracker,
    pending_auto_pcm: Vec<f32>,
    voiced_samples: usize,
    session_origin_ms: Option<i64>,
    pending_prompt: Option<String>,
    vad: VadGate,
}

impl<'a> TinyAsrStreamingSession<'a> {
    pub fn new(engine: &'a TinyAsrSttEngine, speaker: Speaker) -> Result<Self, SttError> {
        let session = if engine.language != "auto" {
            let opt = tinyasr::Options {
                beam: engine.beam,
                ..Default::default()
            };
            Some(
                tinyasr::Session::new(&engine.models, &engine.language, opt)
                    .map_err(|err| SttError::Failed(format!("init tinyasr session: {err}")))?,
            )
        } else {
            None
        };
        Ok(Self {
            engine,
            session,
            tracker: StreamingSegmentTracker::new(speaker, 0),
            pending_auto_pcm: Vec::new(),
            voiced_samples: 0,
            session_origin_ms: None,
            pending_prompt: None,
            vad: VadGate::default(),
        })
    }

    fn apply_prompt_to_session(session: &mut tinyasr::Session<'a>, prompt: Option<&str>) {
        if let Some(ctx) = prompt.map(str::trim).filter(|s| !s.is_empty()) {
            session.set_context(&[(ctx, 1.5)], tinyasr::DEFAULT_CONTEXT_SCORE);
        } else {
            session.set_context(&[], tinyasr::DEFAULT_CONTEXT_SCORE);
        }
    }

    fn maybe_init_auto_session(
        &mut self,
        meeting_id: &MeetingId,
        force: bool,
    ) -> Result<Vec<TranscriptSegment>, SttError> {
        if self.session.is_some() || self.pending_auto_pcm.is_empty() {
            return Ok(Vec::new());
        }
        let ready = if force {
            self.voiced_samples > 0
        } else {
            self.voiced_samples >= AUTO_LID_MIN_VOICED_SAMPLES
                && self.pending_auto_pcm.len() >= AUTO_LID_MIN_BUFFER_SAMPLES
        };
        if !ready {
            return Ok(Vec::new());
        }
        let lang = self.engine.detect_language(&self.pending_auto_pcm);
        let opt = tinyasr::Options {
            beam: self.engine.beam,
            ..Default::default()
        };
        let mut session = tinyasr::Session::new(&self.engine.models, &lang, opt)
            .map_err(|err| SttError::Failed(format!("init auto tinyasr session: {err}")))?;
        Self::apply_prompt_to_session(&mut session, self.pending_prompt.as_deref());
        if let Some(origin) = self.session_origin_ms {
            self.tracker.set_base_ms(origin);
        }
        let buffered = std::mem::take(&mut self.pending_auto_pcm);
        let events = session.push(&buffered);
        self.session = Some(session);
        Ok(self.tracker.apply_events(meeting_id, events))
    }
}

impl StreamingSttSession for TinyAsrStreamingSession<'_> {
    fn set_prompt(&mut self, prompt: Option<&str>) {
        self.pending_prompt = prompt
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        if let Some(ref mut session) = self.session {
            Self::apply_prompt_to_session(session, self.pending_prompt.as_deref());
        }
    }

    #[tracing::instrument(skip(self, frame), fields(meeting_id = %meeting_id, speaker = self.tracker.speaker.as_str()))]
    fn push_frame(
        &mut self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
    ) -> Result<Vec<TranscriptSegment>, SttError> {
        if frame.samples.is_empty() {
            return Ok(Vec::new());
        }
        if self.session_origin_ms.is_none() {
            self.session_origin_ms = Some(frame.start_ms);
            self.tracker.set_base_ms(frame.start_ms);
        }
        let resampled = resample_to_16khz(&frame.samples, frame.sample_rate_hz);
        if let Some(ref mut session) = self.session {
            let events = session.push(&resampled);
            return Ok(self.tracker.apply_events(meeting_id, events));
        }

        let is_speech = self.vad.is_speech(&resampled);
        if is_speech {
            self.voiced_samples = self.voiced_samples.saturating_add(resampled.len());
        }
        self.pending_auto_pcm.extend_from_slice(&resampled);

        // Keep silent idle channels bounded to a 0.5s pre-roll buffer.
        if self.voiced_samples == 0 && self.pending_auto_pcm.len() > AUTO_IDLE_PRE_ROLL_SAMPLES {
            let drop_count = self.pending_auto_pcm.len() - AUTO_IDLE_PRE_ROLL_SAMPLES;
            self.pending_auto_pcm.drain(..drop_count);
            let drop_ms = i64::try_from(drop_count as u64 * 1000 / u64::from(tinyasr::SAMPLE_RATE))
                .unwrap_or(0);
            let next_origin = self
                .session_origin_ms
                .unwrap_or(frame.start_ms)
                .saturating_add(drop_ms);
            self.session_origin_ms = Some(next_origin);
            self.tracker.set_base_ms(next_origin);
        }

        self.maybe_init_auto_session(meeting_id, false)
    }

    #[tracing::instrument(skip(self), fields(meeting_id = %meeting_id, speaker = self.tracker.speaker.as_str()))]
    fn finish(&mut self, meeting_id: &MeetingId) -> Result<Vec<TranscriptSegment>, SttError> {
        let mut out = self.maybe_init_auto_session(meeting_id, true)?;
        if let Some(ref mut session) = self.session {
            let events = session.finish();
            out.extend(self.tracker.apply_events(meeting_id, events));
        }
        if let Some(tail) = self.tracker.finalize_open(meeting_id) {
            out.push(tail);
        }
        self.pending_auto_pcm.clear();
        self.voiced_samples = 0;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_missing_files_when_initialized_then_returns_unavailable() {
        let cfg = TinyAsrRuntimeConfig {
            model_path: PathBuf::from("/nonexistent/en-ru-uk.tzf"),
            vad_path: PathBuf::from("/nonexistent/silero_vad.onnx"),
            lid_path: Some(PathBuf::from("/nonexistent/tinylid.bin")),
        };
        assert!(matches!(
            TinyAsrSttEngine::from_config(&cfg, 2),
            Err(SttError::Unavailable(_))
        ));
    }

    #[test]
    fn given_models_dir_with_tzf_vad_and_lid_when_discovered_then_ignores_symlinks_and_hidden() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        assert!(std::fs::write(dir.path().join(".en-ru-uk.tzf"), b"hidden").is_ok());
        assert!(std::fs::write(dir.path().join(TINYASR_VAD_FILENAME), b"vad").is_ok());
        assert!(discover_tinyasr_runtime(dir.path()).is_none());

        assert!(std::fs::write(dir.path().join(TINYASR_MODEL_FILENAME), b"tzf").is_ok());
        let found = discover_tinyasr_runtime(dir.path());
        assert_eq!(
            found.as_ref().map(|c| c.model_path.as_path()),
            Some(dir.path().join(TINYASR_MODEL_FILENAME).as_path())
        );
        assert_eq!(found.as_ref().and_then(|c| c.lid_path.as_ref()), None);

        assert!(std::fs::write(dir.path().join(TINYASR_LID_FILENAME), b"lid").is_ok());
        let with_lid = discover_tinyasr_runtime(dir.path());
        assert_eq!(
            with_lid.as_ref().and_then(|c| c.lid_path.as_deref()),
            Some(dir.path().join(TINYASR_LID_FILENAME).as_path())
        );

        #[cfg(unix)]
        {
            let Ok(sym_dir) = tempfile::tempdir() else {
                panic!("tempdir failed");
            };
            let _ = std::os::unix::fs::symlink(
                dir.path().join(TINYASR_MODEL_FILENAME),
                sym_dir.path().join(TINYASR_MODEL_FILENAME),
            );
            let _ = std::os::unix::fs::symlink(
                dir.path().join(TINYASR_VAD_FILENAME),
                sym_dir.path().join(TINYASR_VAD_FILENAME),
            );
            assert!(discover_tinyasr_runtime(sym_dir.path()).is_none());
        }
    }

    #[test]
    fn given_words_with_join_flags_when_formatted_then_preserves_spacing() {
        let words = vec![
            tinyasr::Word {
                text: "Hello".to_owned(),
                start: 0.0,
                end: 0.3,
                join: false,
            },
            tinyasr::Word {
                text: "world,".to_owned(),
                start: 0.35,
                end: 0.7,
                join: false,
            },
            tinyasr::Word {
                text: "re".to_owned(),
                start: 0.8,
                end: 0.9,
                join: false,
            },
            tinyasr::Word {
                text: "sync.".to_owned(),
                start: 0.9,
                end: 1.1,
                join: true,
            },
        ];
        assert_eq!(format_tinyasr_words(&words), "Hello world, resync.");
        assert_eq!(format_tinyasr_words(&[]), "");
    }

    #[test]
    fn given_non_16k_samples_when_resampled_then_matches_expected_length() {
        let base = vec![0.25f32; 160];
        assert_eq!(resample_to_16khz(&base, 16_000), base);

        let up = resample_to_16khz(&[0.0, 1.0, 0.0, 1.0], 8_000);
        assert_eq!(up.len(), 8);

        let down = resample_to_16khz(&vec![0.5; 480], 48_000);
        assert_eq!(down.len(), 160);
    }

    #[test]
    fn given_partial_then_commit_events_when_tracked_then_reuses_segment_id_and_dedups() {
        let mid = MeetingId::new();
        let mut tracker = StreamingSegmentTracker::new(Speaker::SelfUser, 5_000);

        let w = |text: &str, start: f32, end: f32, join: bool| tinyasr::Word {
            text: text.to_owned(),
            start,
            end,
            join,
        };

        let p1 = tracker.apply_events(
            &mid,
            vec![tinyasr::Event::Partial {
                open: vec![w("Hello", 0.2, 0.5, false)],
                tail: vec![],
            }],
        );
        assert_eq!(p1.len(), 1);
        assert!(!p1[0].is_final);
        assert_eq!(p1[0].start_ms, 5_200);
        assert_eq!(p1[0].end_ms, 5_500);
        let id = p1[0].id.clone();

        // Identical partial update is deduplicated.
        let dup = tracker.apply_events(
            &mid,
            vec![tinyasr::Event::Partial {
                open: vec![w("Hello", 0.2, 0.5, false)],
                tail: vec![],
            }],
        );
        assert!(dup.is_empty());

        // Updated partial keeps exact same SegmentId.
        let p2 = tracker.apply_events(
            &mid,
            vec![tinyasr::Event::Partial {
                open: vec![w("Hello", 0.2, 0.5, false)],
                tail: vec![w("team.", 0.6, 0.9, false)],
            }],
        );
        assert_eq!(p2.len(), 1);
        assert!(!p2[0].is_final);
        assert_eq!(p2[0].id, id);
        assert_eq!(p2[0].text, "Hello team.");

        // Commit finalizes using the exact same SegmentId and clears open state.
        let fin = tracker.apply_events(
            &mid,
            vec![tinyasr::Event::Commit(vec![
                w("Hello", 0.2, 0.5, false),
                w("team.", 0.6, 0.9, false),
            ])],
        );
        assert_eq!(fin.len(), 1);
        assert!(fin[0].is_final);
        assert_eq!(fin[0].id, id);
        assert_eq!(fin[0].speaker, Speaker::SelfUser);
        assert!(tracker.finalize_open(&mid).is_none());
    }

    #[test]
    fn given_open_partial_on_finish_when_finalized_then_commits_without_orphan() {
        let mid = MeetingId::new();
        let mut tracker = StreamingSegmentTracker::new(Speaker::RemoteParticipants, 1_000);
        let p = tracker.apply_events(
            &mid,
            vec![tinyasr::Event::Partial {
                open: vec![tinyasr::Word {
                    text: "Trailing".to_owned(),
                    start: 1.0,
                    end: 1.4,
                    join: false,
                }],
                tail: vec![],
            }],
        );
        assert_eq!(p.len(), 1);
        let open_id = p[0].id.clone();

        let empty_commit = tracker.apply_events(&mid, vec![tinyasr::Event::Commit(vec![])]);
        assert!(empty_commit.is_empty());

        let flushed = tracker.finalize_open(&mid);
        assert!(matches!(
            flushed,
            Some(TranscriptSegment {
                id,
                speaker: Speaker::RemoteParticipants,
                text,
                is_final: true,
                start_ms: 2_000,
                end_ms: 2_400,
                ..
            }) if id == open_id && text == "Trailing"
        ));
        assert!(tracker.finalize_open(&mid).is_none());
    }

    #[test]
    fn given_mock_engine_when_checked_then_reports_id_and_no_streaming_session() {
        let mock = crate::MockSttEngine::new();
        assert_eq!(mock.engine_id(), "mock-stt");
        assert!(matches!(
            mock.start_streaming_session(Speaker::SelfUser),
            Ok(None)
        ));
    }
}
