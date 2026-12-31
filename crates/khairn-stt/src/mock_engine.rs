use std::sync::atomic::{AtomicUsize, Ordering};

use khairn_domain::{
    AudioFrame, MeetingId, SegmentId, Speaker, SttEngine, SttError, TranscriptSegment,
};

use crate::vad_gate::VadGate;

const SELF_LINES: &[&str] = &[
    "Let's confirm the beta launch date and make sure local SQLite migration is clean.",
    "I'll handle the PipeWire echo-risk badge and test on Wayland next week.",
];

const REMOTE_LINES: &[&str] = &[
    "We should keep launch on June 15 and ship audio saved locally by default.",
    "Agreed — Alex owns the schema migration review before the release tag.",
];

/// Deterministic offline STT adapter used for Phase 1 replay, CLI demos, and CI.
#[derive(Debug, Default)]
pub struct MockSttEngine {
    vad: VadGate,
    self_idx: AtomicUsize,
    remote_idx: AtomicUsize,
}

impl MockSttEngine {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SttEngine for MockSttEngine {
    fn engine_id(&self) -> &str {
        "mock-stt"
    }

    #[tracing::instrument(skip(self, frame), fields(meeting_id = %meeting_id, speaker = frame.speaker.as_str()))]
    fn transcribe_frame(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
    ) -> Result<Option<TranscriptSegment>, SttError> {
        if !self.vad.is_speech(&frame.samples) {
            return Ok(None);
        }

        let text = match frame.speaker {
            Speaker::SelfUser => {
                let idx = self.self_idx.fetch_add(1, Ordering::Relaxed) % SELF_LINES.len();
                SELF_LINES[idx]
            }
            Speaker::RemoteParticipants => {
                let idx = self.remote_idx.fetch_add(1, Ordering::Relaxed) % REMOTE_LINES.len();
                REMOTE_LINES[idx]
            }
        };

        Ok(Some(TranscriptSegment {
            id: SegmentId::new(),
            meeting_id: meeting_id.clone(),
            speaker: frame.speaker,
            text: text.to_owned(),
            start_ms: frame.start_ms,
            end_ms: frame.start_ms.saturating_add(2_400),
            is_final: true,
            speaker_id: None,
            speaker_label: None,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_silent_frame_when_transcribed_then_returns_none() {
        let engine = MockSttEngine::new();
        let frame = AudioFrame {
            speaker: Speaker::SelfUser,
            sample_rate_hz: 16_000,
            start_ms: 0,
            samples: vec![0.0; 160],
        };
        assert_eq!(engine.transcribe_frame(&MeetingId::new(), &frame), Ok(None));
    }

    #[test]
    fn given_speech_frame_when_transcribed_then_preserves_speaker_attribution() {
        let engine = MockSttEngine::new();
        let frame = AudioFrame {
            speaker: Speaker::RemoteParticipants,
            sample_rate_hz: 16_000,
            start_ms: 3_000,
            samples: vec![0.15; 160],
        };
        let res = engine.transcribe_frame(&MeetingId::new(), &frame);
        assert!(matches!(
            res,
            Ok(Some(TranscriptSegment {
                speaker: Speaker::RemoteParticipants,
                is_final: true,
                ..
            }))
        ));
    }
}
