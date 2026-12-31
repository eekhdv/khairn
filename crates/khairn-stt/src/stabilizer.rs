use khairn_domain::{MeetingId, SegmentId, Speaker, TranscriptSegment};

use crate::vad_gate::VadGate;

#[derive(Debug)]
struct ActiveUtterance {
    id: SegmentId,
    start_ms: i64,
    last_speech_ms: i64,
    text: String,
}

/// Tracks active speech utterances per speaker and stabilizes streaming transcripts
/// from `Partial` (`is_final = false`) into committed `Final` (`is_final = true`)
/// segments sharing the exact same `SegmentId`.
#[derive(Debug)]
pub struct TranscriptStabilizer {
    vad: VadGate,
    silence_hangover_ms: i64,
    max_utterance_ms: i64,
    self_active: Option<ActiveUtterance>,
    remote_active: Option<ActiveUtterance>,
}

impl TranscriptStabilizer {
    pub fn new(vad: VadGate, silence_hangover_ms: i64, max_utterance_ms: i64) -> Self {
        Self {
            vad,
            silence_hangover_ms,
            max_utterance_ms,
            self_active: None,
            remote_active: None,
        }
    }

    fn slot_mut(&mut self, speaker: Speaker) -> &mut Option<ActiveUtterance> {
        match speaker {
            Speaker::SelfUser => &mut self.self_active,
            Speaker::RemoteParticipants => &mut self.remote_active,
        }
    }

    /// Ingests one VAD-evaluated audio frame and returns any emitted partial or final segments.
    pub fn ingest(
        &mut self,
        meeting_id: &MeetingId,
        speaker: Speaker,
        frame_ms: i64,
        samples: &[f32],
        text_hypothesis: &str,
    ) -> Vec<TranscriptSegment> {
        let is_speech = self.vad.is_speech(samples);
        let silence_hangover_ms = self.silence_hangover_ms;
        let max_utterance_ms = self.max_utterance_ms;
        let slot = self.slot_mut(speaker);
        let mut out = Vec::new();

        if is_speech {
            let trimmed = text_hypothesis.trim();
            match slot {
                Some(active) => {
                    active.last_speech_ms = frame_ms;
                    if !trimmed.is_empty() {
                        active.text = trimmed.to_owned();
                    }
                    let is_over_limit =
                        frame_ms.saturating_sub(active.start_ms) >= max_utterance_ms;
                    let seg = TranscriptSegment {
                        id: active.id.clone(),
                        meeting_id: meeting_id.clone(),
                        speaker,
                        text: active.text.clone(),
                        start_ms: active.start_ms,
                        end_ms: frame_ms,
                        is_final: is_over_limit,
                        speaker_id: None,
                        speaker_label: None,
                    };
                    out.push(seg);
                    if is_over_limit {
                        *slot = None;
                    }
                }
                None => {
                    let id = SegmentId::new();
                    let active = ActiveUtterance {
                        id: id.clone(),
                        start_ms: frame_ms,
                        last_speech_ms: frame_ms,
                        text: trimmed.to_owned(),
                    };
                    out.push(TranscriptSegment {
                        id,
                        meeting_id: meeting_id.clone(),
                        speaker,
                        text: active.text.clone(),
                        start_ms: frame_ms,
                        end_ms: frame_ms,
                        is_final: false,
                        speaker_id: None,
                        speaker_label: None,
                    });
                    *slot = Some(active);
                }
            }
        } else if let Some(active) = slot.as_ref() {
            let silence_elapsed = frame_ms.saturating_sub(active.last_speech_ms);
            if silence_elapsed >= silence_hangover_ms {
                let committed = slot.take();
                if let Some(done) = committed {
                    out.push(TranscriptSegment {
                        id: done.id,
                        meeting_id: meeting_id.clone(),
                        speaker,
                        text: done.text,
                        start_ms: done.start_ms,
                        end_ms: frame_ms,
                        is_final: true,
                        speaker_id: None,
                        speaker_label: None,
                    });
                }
            }
        }

        out
    }

    /// Commits any in-flight partial utterances as finalized segments (called on meeting Stop).
    pub fn flush(&mut self, meeting_id: &MeetingId) -> Vec<TranscriptSegment> {
        let mut out = Vec::new();
        for (speaker, active_opt) in [
            (Speaker::SelfUser, self.self_active.take()),
            (Speaker::RemoteParticipants, self.remote_active.take()),
        ] {
            if let Some(done) = active_opt {
                out.push(TranscriptSegment {
                    id: done.id,
                    meeting_id: meeting_id.clone(),
                    speaker,
                    text: done.text,
                    start_ms: done.start_ms,
                    end_ms: done.last_speech_ms,
                    is_final: true,
                    speaker_id: None,
                    speaker_label: None,
                });
            }
        }
        out
    }
}

impl Default for TranscriptStabilizer {
    fn default() -> Self {
        Self::new(VadGate::default(), 600, 8_000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_speech_then_silence_when_stabilized_then_partial_and_final_share_segment_id() {
        let mut stab = TranscriptStabilizer::new(VadGate::new(0.02), 600, 8_000);
        let mid = MeetingId::new();
        let speech = vec![0.15; 160];
        let silence = vec![0.0; 160];

        let p1 = stab.ingest(&mid, Speaker::SelfUser, 0, &speech, "hello");
        assert_eq!(p1.len(), 1);
        assert!(!p1[0].is_final);
        let first_id = p1[0].id.clone();

        let p2 = stab.ingest(&mid, Speaker::SelfUser, 300, &speech, "hello team");
        assert_eq!(p2.len(), 1);
        assert!(!p2[0].is_final);
        assert_eq!(p2[0].id, first_id);

        // Short silence inside hangover does not finalize yet.
        let s1 = stab.ingest(&mid, Speaker::SelfUser, 500, &silence, "");
        assert!(s1.is_empty());

        // Crossing hangover commits Final with the exact same SegmentId.
        let fin = stab.ingest(&mid, Speaker::SelfUser, 1_000, &silence, "");
        assert_eq!(fin.len(), 1);
        assert!(fin[0].is_final);
        assert_eq!(fin[0].id, first_id);
        assert_eq!(fin[0].text, "hello team");

        // Next utterance receives a brand-new SegmentId.
        let next = stab.ingest(&mid, Speaker::SelfUser, 1_500, &speech, "next topic");
        assert_eq!(next.len(), 1);
        assert_ne!(next[0].id, first_id);
    }

    #[test]
    fn given_interleaved_speakers_when_flushed_then_commits_both_independently() {
        let mut stab = TranscriptStabilizer::default();
        let mid = MeetingId::new();
        let speech = vec![0.15; 160];

        let _ = stab.ingest(&mid, Speaker::SelfUser, 0, &speech, "my point");
        let _ = stab.ingest(
            &mid,
            Speaker::RemoteParticipants,
            200,
            &speech,
            "their reply",
        );

        let flushed = stab.flush(&mid);
        assert_eq!(flushed.len(), 2);
        assert!(flushed.iter().all(|s| s.is_final));
    }
}
