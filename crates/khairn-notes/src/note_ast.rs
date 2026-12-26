use khairn_domain::{
    EnhancedBlock, EnhancedBlockId, InferencePriority, LlmEngine, LlmRequest, NotesError,
    ShorthandBlock, TranscriptSegment,
};

use crate::diff_ops::compute_inline_diff;

const SYSTEM_PROMPT: &str = "Expand the user's shorthand bullet using only factual details from the transcript. Keep the user's shorthand phrasing intact at the start.";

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
        prompt_lines.push(format!("- [{}] {}", seg.speaker.display_label(), seg.text));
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
    use khairn_domain::{
        InferenceError, LlmResponse, MeetingId, SegmentId, ShorthandBlockId, Speaker,
    };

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
}
