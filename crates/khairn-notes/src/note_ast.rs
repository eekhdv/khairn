use khairn_domain::{
    EnhancedBlock, EnhancedBlockId, InferencePriority, LlmEngine, LlmRequest, NotesError,
    ShorthandBlock, ShorthandBlockId, TranscriptSegment,
};

use crate::diff_ops::compute_inline_diff;

const SYSTEM_PROMPT: &str = include_str!("prompts/shorthand_enhance_prompt.md");
const SUMMARY_SYSTEM_PROMPT: &str = include_str!("prompts/meeting_summary_prompt.md");

const MIN_SUMMARY_WORDS: usize = 8;

const META_REFUSAL_PATTERNS: &[&str] = &[
    "the provided transcript",
    "there is not enough information",
    "does not contain enough",
    "insufficient information",
    "only a greeting",
    "cannot generate a summary",
    "no substantive content",
    "nothing to summarize",
];

fn is_meta_refusal(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    META_REFUSAL_PATTERNS
        .iter()
        .any(|pattern| lower.contains(pattern))
}

/// Synthesizes a concise, grounded summary for a finished meeting from its transcript
/// and optional manual shorthand notes.
#[tracing::instrument(skip(segments, shorthand, llm), fields(segment_count = segments.len(), note_count = shorthand.len()))]
pub fn synthesize_meeting_summary(
    meeting_title: &str,
    segments: &[TranscriptSegment],
    shorthand: &[ShorthandBlock],
    llm: &dyn LlmEngine,
) -> Result<Option<String>, NotesError> {
    if segments.is_empty() && shorthand.is_empty() {
        return Ok(None);
    }

    let total_words: usize = segments
        .iter()
        .map(|seg| seg.text.split_whitespace().count())
        .sum::<usize>()
        + shorthand
            .iter()
            .map(|note| note.text.split_whitespace().count())
            .sum::<usize>();
    if total_words < MIN_SUMMARY_WORDS {
        return Ok(None);
    }

    let mut prompt = String::new();
    prompt.push_str(&format!("Meeting: {meeting_title}\n"));
    if !shorthand.is_empty() {
        prompt.push_str("\nManual notes:\n");
        for note in shorthand {
            let trimmed = note.text.trim();
            if !trimmed.is_empty() {
                prompt.push_str(&format!("- {trimmed}\n"));
            }
        }
    }
    if !segments.is_empty() {
        prompt.push_str("\nTranscript:\n");
        for seg in segments {
            let mins = seg.start_ms.max(0) / 60_000;
            let secs = (seg.start_ms.max(0) / 1_000) % 60;
            let label = if seg.speaker == khairn_domain::Speaker::SelfUser {
                "You"
            } else {
                seg.speaker_label
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| seg.speaker.display_label())
            };
            prompt.push_str(&format!(
                "[{mins:02}:{secs:02}] {label}: {}\n",
                seg.text.trim()
            ));
        }
    }

    let response = llm
        .generate(&LlmRequest {
            priority: InferencePriority::P2Notes,
            system_prompt: SUMMARY_SYSTEM_PROMPT.to_owned(),
            user_prompt: prompt,
            shorthand_anchor: None,
            max_tokens: 420,
        })
        .map_err(|err| NotesError::SynthesisFailed(err.to_string()))?;

    let trimmed = response.text.trim();
    if trimmed.is_empty() || is_meta_refusal(trimmed) {
        Ok(None)
    } else {
        Ok(Some(trimmed.to_owned()))
    }
}

/// Computes the next revision number for a shorthand block's Layer 1 expansion (`0 -> 1 -> 2`).
pub fn next_revision(existing: &[EnhancedBlock], shorthand_block_id: &ShorthandBlockId) -> u32 {
    existing
        .iter()
        .filter(|b| &b.shorthand_block_id == shorthand_block_id)
        .map(|b| b.revision)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

/// Synthesizes Layer 1 enhanced blocks for immutable Layer 0 shorthand blocks,
/// honoring cooperative cancellation when a higher-priority `P1` job arrives.
pub fn synthesize_meeting_notes(
    shorthand: &[ShorthandBlock],
    segments: &[TranscriptSegment],
    existing_enhanced: &[EnhancedBlock],
    llm: &dyn LlmEngine,
    mut should_cancel: impl FnMut() -> bool,
    created_at_ms: i64,
) -> Result<Vec<EnhancedBlock>, NotesError> {
    let mut results = Vec::new();
    for block in shorthand {
        if should_cancel() {
            break;
        }
        if block.text.trim().is_empty() {
            continue;
        }
        let rev = next_revision(existing_enhanced, &block.id);
        let enhanced = synthesize_enhanced_block(block, segments, llm, rev, created_at_ms)?;
        results.push(enhanced);
    }
    Ok(results)
}

/// Synthesizes a new Layer 1 `EnhancedBlock` from an immutable Layer 0 `ShorthandBlock`
/// and finalized transcript segments (ADR-0005).
///
/// The type signature takes `&ShorthandBlock` (shared immutable reference) so Layer 0
/// user text can never be mutated by AI synthesis.
#[tracing::instrument(skip(shorthand, segments, llm), fields(meeting_id = %shorthand.meeting_id, segment_count = segments.len()))]
pub fn synthesize_enhanced_block(
    shorthand: &ShorthandBlock,
    segments: &[TranscriptSegment],
    llm: &dyn LlmEngine,
    revision: u32,
    created_at_ms: i64,
) -> Result<EnhancedBlock, NotesError> {
    if shorthand.text.trim().is_empty() {
        return Err(NotesError::Validation(
            "cannot enhance empty shorthand block".to_owned(),
        ));
    }

    let mut prompt_lines = Vec::with_capacity(segments.len());
    let mut source_segment_ids = Vec::with_capacity(segments.len());
    for seg in segments {
        let label = if seg.speaker == khairn_domain::Speaker::SelfUser {
            "You"
        } else {
            seg.speaker_label
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| seg.speaker.display_label())
        };
        prompt_lines.push(format!("- [{label}] {}", seg.text));
        source_segment_ids.push(seg.id.clone());
    }

    let response = llm
        .generate(&LlmRequest {
            priority: InferencePriority::P2Notes,
            system_prompt: SYSTEM_PROMPT.to_owned(),
            user_prompt: prompt_lines.join("\n"),
            shorthand_anchor: Some(shorthand.text.clone()),
            max_tokens: 256,
        })
        .map_err(|err| NotesError::SynthesisFailed(err.to_string()))?;

    let diff_ops = compute_inline_diff(&shorthand.text, &response.text);

    Ok(EnhancedBlock {
        id: EnhancedBlockId::new(),
        shorthand_block_id: shorthand.id.clone(),
        meeting_id: shorthand.meeting_id.clone(),
        revision,
        content: response.text,
        diff_ops,
        source_segment_ids,
        model_id: response.model_id,
        created_at_ms,
    })
}

#[cfg(test)]
mod tests {
    use khairn_domain::{InferenceError, LlmResponse, MeetingId, SegmentId, Speaker};

    use super::*;

    struct TestLlm;

    impl LlmEngine for TestLlm {
        fn model_id(&self) -> &str {
            "test-llm"
        }

        fn generate(&self, request: &LlmRequest) -> Result<LlmResponse, InferenceError> {
            let anchor = request.shorthand_anchor.clone().unwrap_or_default();
            Ok(LlmResponse {
                text: format!("{anchor} — confirmed owner is Alex"),
                model_id: self.model_id().to_owned(),
            })
        }
    }

    #[test]
    fn given_shorthand_block_when_synthesized_then_layer0_stays_immutable_and_links_provenance() {
        let meeting_id = MeetingId::new();
        let shorthand = ShorthandBlock {
            id: ShorthandBlockId::new(),
            meeting_id: meeting_id.clone(),
            order_index: 0,
            text: "migration owner".to_owned(),
            created_at_ms: 1000,
            updated_at_ms: 1000,
        };
        let original_text = shorthand.text.clone();
        let seg_id = SegmentId::new();
        let segments = vec![TranscriptSegment {
            id: seg_id.clone(),
            meeting_id,
            speaker: Speaker::RemoteParticipants,
            text: "Alex owns the migration.".to_owned(),
            start_ms: 0,
            end_ms: 2000,
            is_final: true,
            speaker_id: None,
            speaker_label: None,
        }];

        let enhanced = synthesize_enhanced_block(&shorthand, &segments, &TestLlm, 1, 2500);
        assert!(enhanced.is_ok());
        assert_eq!(shorthand.text, original_text);
        if let Ok(block) = enhanced {
            assert_eq!(block.shorthand_block_id, shorthand.id);
            assert_eq!(block.source_segment_ids, vec![seg_id]);
            assert_eq!(block.revision, 1);
            assert!(!block.diff_ops.is_empty());
        }
    }

    #[test]
    fn given_existing_revisions_when_synthesized_then_increments_revision_and_honors_cancel() {
        let meeting_id = MeetingId::new();
        let sh1 = ShorthandBlock {
            id: ShorthandBlockId::new(),
            meeting_id: meeting_id.clone(),
            order_index: 0,
            text: "first item".to_owned(),
            created_at_ms: 100,
            updated_at_ms: 100,
        };
        let sh2 = ShorthandBlock {
            id: ShorthandBlockId::new(),
            meeting_id: meeting_id.clone(),
            order_index: 1,
            text: "second item".to_owned(),
            created_at_ms: 200,
            updated_at_ms: 200,
        };
        let segs = vec![TranscriptSegment {
            id: SegmentId::new(),
            meeting_id: meeting_id.clone(),
            speaker: Speaker::SelfUser,
            text: "Let's finalize both items.".to_owned(),
            start_ms: 0,
            end_ms: 1_000,
            is_final: true,
            speaker_id: None,
            speaker_label: None,
        }];

        let first_pass = synthesize_meeting_notes(
            &[sh1.clone(), sh2.clone()],
            &segs,
            &[],
            &TestLlm,
            || false,
            1_000,
        );
        assert!(matches!(first_pass, Ok(ref v) if v.len() == 2 && v[0].revision == 1));
        if let Ok(existing) = first_pass {
            assert_eq!(next_revision(&existing, &sh1.id), 2);
            let mut calls = 0usize;
            let cancelled = synthesize_meeting_notes(
                &[sh1, sh2],
                &segs,
                &existing,
                &TestLlm,
                || {
                    calls += 1;
                    calls > 1
                },
                2_000,
            );
            assert!(matches!(cancelled, Ok(ref v) if v.len() == 1 && v[0].revision == 2));
        }
    }

    #[test]
    fn given_empty_meeting_when_summarized_then_returns_none_and_non_empty_calls_llm() {
        let empty = synthesize_meeting_summary("Empty", &[], &[], &TestLlm);
        assert!(matches!(empty, Ok(None)));

        let meeting_id = MeetingId::new();
        let segs = vec![TranscriptSegment {
            id: SegmentId::new(),
            meeting_id,
            speaker: Speaker::SelfUser,
            text: "Create the website design first, then schedule a follow-up call.".to_owned(),
            start_ms: 5_000,
            end_ms: 10_000,
            is_final: true,
            speaker_id: None,
            speaker_label: None,
        }];
        let res = synthesize_meeting_summary("Design Sync", &segs, &[], &TestLlm);
        assert!(matches!(res, Ok(Some(ref text)) if !text.is_empty()));
    }

    #[test]
    fn given_short_greeting_transcript_when_summarized_then_skips_llm_and_returns_none() {
        struct PanicIfCalledLlm;
        impl LlmEngine for PanicIfCalledLlm {
            fn model_id(&self) -> &str {
                "never-called"
            }

            fn generate(&self, _request: &LlmRequest) -> Result<LlmResponse, InferenceError> {
                panic!("LLM must not be invoked for trivial short transcripts");
            }
        }

        let meeting_id = MeetingId::new();
        let segs = vec![TranscriptSegment {
            id: SegmentId::new(),
            meeting_id,
            speaker: Speaker::SelfUser,
            text: "Hello everyone test mic".to_owned(),
            start_ms: 0,
            end_ms: 3_000,
            is_final: true,
            speaker_id: None,
            speaker_label: None,
        }];
        let res = synthesize_meeting_summary("Short Clip", &segs, &[], &PanicIfCalledLlm);
        assert!(matches!(res, Ok(None)));
    }

    #[test]
    fn given_llm_meta_refusal_output_when_summarized_then_returns_none() {
        struct RefusalLlm;
        impl LlmEngine for RefusalLlm {
            fn model_id(&self) -> &str {
                "refusal-llm"
            }

            fn generate(&self, _request: &LlmRequest) -> Result<LlmResponse, InferenceError> {
                Ok(LlmResponse {
                    text:
                        "The provided transcript contains only a greeting and nothing to summarize."
                            .to_owned(),
                    model_id: self.model_id().to_owned(),
                })
            }
        }

        let meeting_id = MeetingId::new();
        let segs = vec![TranscriptSegment {
            id: SegmentId::new(),
            meeting_id,
            speaker: Speaker::SelfUser,
            text: "Hello everyone thanks for joining the quick test call today.".to_owned(),
            start_ms: 0,
            end_ms: 6_000,
            is_final: true,
            speaker_id: None,
            speaker_label: None,
        }];
        let res = synthesize_meeting_summary("Test Call", &segs, &[], &RefusalLlm);
        assert!(matches!(res, Ok(None)));
    }
}
