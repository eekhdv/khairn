use std::collections::HashMap;

use khairn_domain::{Citation, EnhancedBlock, Meeting, ShorthandBlock, TranscriptSegment};

fn format_mm_ss(elapsed_ms: i64) -> String {
    let total_secs = elapsed_ms.max(0) / 1_000;
    let hours = total_secs / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

fn format_duration(
    started_at_ms: i64,
    ended_at_ms: Option<i64>,
    active_duration_ms: Option<i64>,
) -> Option<String> {
    let span_ms = match active_duration_ms.filter(|&ms| ms > 0) {
        Some(active) => active,
        None => {
            let end = ended_at_ms?;
            if end <= started_at_ms {
                return None;
            }
            end - started_at_ms
        }
    };
    let total_secs = span_ms / 1_000;
    if total_secs < 60 {
        return Some(format!("{total_secs}s"));
    }
    let hours = total_secs / 3_600;
    let mins = (total_secs % 3_600) / 60;
    if hours > 0 {
        Some(format!("{hours}h {mins}m"))
    } else {
        Some(format!("{mins}m"))
    }
}

/// Exports a meeting's summary, layered notes, citations, and full transcript to Markdown.
pub fn export_meeting_markdown(
    meeting: &Meeting,
    shorthand: &[ShorthandBlock],
    enhanced: &[EnhancedBlock],
    segments: &[TranscriptSegment],
    citations: &[Citation],
) -> String {
    let mut latest_by_anchor: HashMap<&str, &EnhancedBlock> = HashMap::new();
    for block in enhanced {
        latest_by_anchor
            .entry(block.shorthand_block_id.as_str())
            .and_modify(|existing| {
                if block.revision >= existing.revision {
                    *existing = block;
                }
            })
            .or_insert(block);
    }

    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", meeting.title));
    if let Some(duration) = format_duration(
        meeting.started_at_ms,
        meeting.ended_at_ms,
        meeting.active_duration_ms,
    ) {
        out.push_str(&format!("- **Duration**: {duration}\n"));
    }
    out.push_str(&format!(
        "- **Mode**: `{}`\n- **Audio retained locally**: `{}`\n\n",
        meeting.capture_mode.as_str(),
        meeting.audio_retained
    ));

    if let Some(summary) = meeting
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        out.push_str("## Summary\n\n");
        out.push_str(summary);
        out.push_str("\n\n");
    }

    if !shorthand.is_empty() {
        out.push_str("## Notes\n\n");
        let mut ordered: Vec<&ShorthandBlock> = shorthand.iter().collect();
        ordered.sort_by_key(|b| b.order_index);
        for item in ordered {
            out.push_str(&format!("- **{}**\n", item.text));
            if let Some(exp) = latest_by_anchor.get(item.id.as_str()) {
                out.push_str(&format!("  - {}\n", exp.content));
            }
        }
        out.push('\n');
    }

    if !citations.is_empty() {
        out.push_str("## Sources\n\n");
        for cite in citations {
            out.push_str(&format!("- [{}] \"{}\"\n", cite.span, cite.quote_excerpt));
        }
        out.push('\n');
    }

    if !segments.is_empty() {
        out.push_str("## Transcript\n\n");
        let mut ordered_segs: Vec<&TranscriptSegment> = segments.iter().collect();
        ordered_segs.sort_by_key(|s| s.start_ms);
        for seg in ordered_segs {
            let label = if seg.speaker == khairn_domain::Speaker::SelfUser {
                "You"
            } else {
                seg.speaker_label
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| seg.speaker.display_label())
            };
            out.push_str(&format!(
                "- **[{}] {label}**: {}\n",
                format_mm_ss(seg.start_ms),
                seg.text.trim()
            ));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use khairn_domain::{
        CaptureMode, MeetingId, MeetingState, SegmentId, ShorthandBlockId, Speaker,
    };

    use super::*;

    #[test]
    fn given_summary_notes_and_transcript_when_exported_then_includes_all_sections() {
        let meeting_id = MeetingId::new();
        let meeting = Meeting {
            id: meeting_id.clone(),
            title: "Weekly Sync".to_owned(),
            state: MeetingState::Stopped,
            capture_mode: CaptureMode::Replay,
            started_at_ms: 0,
            ended_at_ms: Some(120_000),
            audio_retained: true,
            audio_path: None,
            profile_used: "balanced".to_owned(),
            summary: Some("Aligned on the Friday ship checklist.".to_owned()),
            trigger_source: khairn_domain::RecordingTrigger::Manual,
            detected_app: None,
            active_duration_ms: None,
            calendar_event_uid: None,
            calendar_attendees: Vec::new(),
        };
        let sh = ShorthandBlock {
            id: ShorthandBlockId::new(),
            meeting_id: meeting_id.clone(),
            order_index: 0,
            text: "ship checklist".to_owned(),
            created_at_ms: 100,
            updated_at_ms: 100,
        };
        let seg = TranscriptSegment {
            id: SegmentId::new(),
            meeting_id,
            speaker: Speaker::SelfUser,
            text: "Let's finalize the release checklist today.".to_owned(),
            start_ms: 14_000,
            end_ms: 18_000,
            is_final: true,
            speaker_id: None,
            speaker_label: None,
        };
        let md = export_meeting_markdown(&meeting, &[sh], &[], &[seg], &[]);
        assert!(md.contains("# Weekly Sync"));
        assert!(md.contains("- **Duration**: 2m"));
        assert!(md.contains("## Summary"));
        assert!(md.contains("Aligned on the Friday ship checklist."));
        assert!(md.contains("- **ship checklist**"));
        assert!(md.contains("## Transcript"));
        assert!(md.contains("[00:14] You**: Let's finalize the release checklist today."));
    }
}
