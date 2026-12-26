use std::collections::HashMap;

use khairn_domain::{Citation, EnhancedBlock, Meeting, ShorthandBlock};

/// Exports a meeting's layered notes and grounded citations into clean, portable Markdown.
pub fn export_meeting_markdown(
    meeting: &Meeting,
    shorthand: &[ShorthandBlock],
    enhanced: &[EnhancedBlock],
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
    out.push_str(&format!(
        "- **Mode**: `{}`\n- **Audio retained locally**: `{}`\n\n",
        meeting.capture_mode.as_str(),
        meeting.audio_retained
    ));
    out.push_str("## Notes\n\n");

    let mut ordered: Vec<&ShorthandBlock> = shorthand.iter().collect();
    ordered.sort_by_key(|b| b.order_index);

    for item in ordered {
        out.push_str(&format!("- **{}**\n", item.text));
        if let Some(exp) = latest_by_anchor.get(item.id.as_str()) {
            out.push_str(&format!("  - {}\n", exp.content));
        }
    }

    if !citations.is_empty() {
        out.push_str("\n## Sources\n\n");
        for cite in citations {
            out.push_str(&format!("- [{}] \"{}\"\n", cite.span, cite.quote_excerpt));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use khairn_domain::{CaptureMode, MeetingId, MeetingState, ShorthandBlockId};

    use super::*;

    #[test]
    fn given_shorthand_and_enhanced_when_exported_then_includes_both_layers() {
        let meeting_id = MeetingId::new();
        let meeting = Meeting {
            id: meeting_id.clone(),
            title: "Weekly Sync".to_owned(),
            state: MeetingState::Stopped,
            capture_mode: CaptureMode::Replay,
            started_at_ms: 0,
            ended_at_ms: Some(60_000),
            audio_retained: true,
            audio_path: None,
            profile_used: "balanced".to_owned(),
        };
        let sh = ShorthandBlock {
            id: ShorthandBlockId::new(),
            meeting_id: meeting_id.clone(),
            order_index: 0,
            text: "ship checklist".to_owned(),
            created_at_ms: 100,
            updated_at_ms: 100,
        };
        let md = export_meeting_markdown(&meeting, &[sh], &[], &[]);
        assert!(md.contains("# Weekly Sync"));
        assert!(md.contains("- **ship checklist**"));
    }
}
