use khairn_domain::{DiffOp, DiffOpKind};

/// Computes a deterministic, non-destructive inline diff between the user's Layer 0
/// shorthand text and the AI-generated Layer 1 expansion.
///
/// Handles prefix expansions directly and falls back to ordered anchor-word alignment
/// so leading, mid-sentence, and trailing AI additions are all highlighted cleanly
/// while preserving every matching user shorthand word as `DiffOpKind::Equal`.
pub fn compute_inline_diff(shorthand: &str, enhanced: &str) -> Vec<DiffOp> {
    let trimmed_anchor = shorthand.trim();
    let trimmed_enhanced = enhanced.trim();

    if trimmed_enhanced.is_empty() {
        return Vec::new();
    }

    if trimmed_anchor.is_empty() {
        return vec![DiffOp {
            kind: DiffOpKind::Insert,
            text: trimmed_enhanced.to_owned(),
        }];
    }

    if let Some(rest) = trimmed_enhanced.strip_prefix(trimmed_anchor) {
        let mut ops = vec![DiffOp {
            kind: DiffOpKind::Equal,
            text: trimmed_anchor.to_owned(),
        }];
        if !rest.is_empty() {
            ops.push(DiffOp {
                kind: DiffOpKind::Insert,
                text: rest.to_owned(),
            });
        }
        return ops;
    }

    let anchor_words: Vec<&str> = trimmed_anchor.split_whitespace().collect();
    let enhanced_words: Vec<&str> = trimmed_enhanced.split_whitespace().collect();

    let mut ops: Vec<DiffOp> = Vec::new();
    let mut anchor_idx = 0usize;

    for (pos, word) in enhanced_words.iter().enumerate() {
        let matched =
            anchor_idx < anchor_words.len() && word.eq_ignore_ascii_case(anchor_words[anchor_idx]);
        let kind = if matched {
            anchor_idx += 1;
            DiffOpKind::Equal
        } else {
            DiffOpKind::Insert
        };
        let piece = if pos > 0 {
            format!(" {word}")
        } else {
            (*word).to_owned()
        };

        if let Some(last) = ops.last_mut() {
            if last.kind == kind {
                last.text.push_str(&piece);
                continue;
            }
        }
        ops.push(DiffOp { kind, text: piece });
    }

    ops
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_prefix_preserving_expansion_when_diffed_then_marks_anchor_equal_and_tail_insert() {
        let ops = compute_inline_diff("launch date", "launch date — moved to June 15");
        assert_eq!(ops.len(), 2);
        assert_eq!(ops[0].kind, DiffOpKind::Equal);
        assert_eq!(ops[0].text, "launch date");
        assert_eq!(ops[1].kind, DiffOpKind::Insert);
        assert_eq!(ops[1].text, " — moved to June 15");
    }

    #[test]
    fn given_identical_text_when_diffed_then_emits_only_equal_op() {
        let ops = compute_inline_diff("budget approved", "budget approved");
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].kind, DiffOpKind::Equal);
    }

    #[test]
    fn given_leading_and_mid_sentence_insertions_when_diffed_then_keeps_anchor_words_equal() {
        let ops = compute_inline_diff("launch date", "Confirmed launch target date is June 15");
        let equal_text: String = ops
            .iter()
            .filter(|op| op.kind == DiffOpKind::Equal)
            .map(|op| op.text.as_str())
            .collect();
        let inserted_text: String = ops
            .iter()
            .filter(|op| op.kind == DiffOpKind::Insert)
            .map(|op| op.text.as_str())
            .collect();
        assert!(equal_text.contains("launch"));
        assert!(equal_text.contains("date"));
        assert!(inserted_text.contains("Confirmed"));
        assert!(inserted_text.contains("target"));
        assert!(inserted_text.contains("June 15"));
    }
}
