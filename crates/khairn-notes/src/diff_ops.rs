use khairn_domain::{DiffOp, DiffOpKind};

/// Computes a deterministic, non-destructive inline diff between the user's Layer 0
/// shorthand text and the AI-generated Layer 1 expansion.
///
/// Every token matching the shorthand anchor prefix is emitted as `DiffOpKind::Equal`,
/// while new context synthesized by the local model is emitted as `DiffOpKind::Insert`.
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

    // Fallback: word-level longest common prefix, keeping remainder as Insert.
    let anchor_words: Vec<&str> = trimmed_anchor.split_whitespace().collect();
    let enhanced_words: Vec<&str> = trimmed_enhanced.split_whitespace().collect();
    let common_len = anchor_words
        .iter()
        .zip(enhanced_words.iter())
        .take_while(|(a, b)| a.eq_ignore_ascii_case(b))
        .count();

    let mut ops = Vec::new();
    if common_len > 0 {
        ops.push(DiffOp {
            kind: DiffOpKind::Equal,
            text: enhanced_words[..common_len].join(" "),
        });
    }
    if common_len < enhanced_words.len() {
        let prefix_space = if common_len > 0 { " " } else { "" };
        ops.push(DiffOp {
            kind: DiffOpKind::Insert,
            text: format!("{prefix_space}{}", enhanced_words[common_len..].join(" ")),
        });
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
}
