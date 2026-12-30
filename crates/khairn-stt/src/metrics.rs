use serde::Serialize;

/// Word or character error rate computed via Levenshtein edit distance.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorRate {
    pub substitutions_and_edits: usize,
    pub reference_len: usize,
    pub rate: f64,
}

fn map_normalized_char(ch: char) -> char {
    match ch {
        'ё' | 'Ё' => 'е',
        other => other,
    }
}

/// Lowercases Latin and Cyrillic text, maps `ё` to `е`, removes punctuation and symbols
/// (preserving internal apostrophes such as `let's` and splitting hyphens into spaces),
/// and returns normalized word tokens.
pub fn normalize_for_wer(text: &str) -> Vec<String> {
    let mut cleaned = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    for (idx, &raw_ch) in chars.iter().enumerate() {
        let mapped = map_normalized_char(raw_ch);
        if mapped.is_alphanumeric() {
            for lower in mapped.to_lowercase() {
                cleaned.push(lower);
            }
        } else if (mapped == '\'' || mapped == '\u{2019}')
            && idx > 0
            && idx + 1 < chars.len()
            && chars[idx - 1].is_alphanumeric()
            && chars[idx + 1].is_alphanumeric()
        {
            cleaned.push('\'');
        } else {
            cleaned.push(' ');
        }
    }
    cleaned.split_whitespace().map(str::to_owned).collect()
}

/// Splits text on whitespace while preserving casing and punctuation.
pub fn tokenize_raw(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

/// Computes Levenshtein edit distance between two token slices with O(min(n, m)) memory.
pub fn levenshtein_distance<T: PartialEq>(reference: &[T], hypothesis: &[T]) -> usize {
    let n = reference.len();
    let m = hypothesis.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr = vec![0usize; m + 1];
    for (i, ref_tok) in reference.iter().enumerate() {
        curr[0] = i + 1;
        for (j, hyp_tok) in hypothesis.iter().enumerate() {
            let cost = usize::from(ref_tok != hyp_tok);
            let del = prev[j + 1] + 1;
            let ins = curr[j] + 1;
            let sub = prev[j] + cost;
            curr[j + 1] = del.min(ins).min(sub);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[m]
}

fn error_rate_from_counts(edits: usize, reference_len: usize) -> ErrorRate {
    let rate = if reference_len == 0 {
        if edits == 0 {
            0.0
        } else {
            1.0
        }
    } else {
        edits as f64 / reference_len as f64
    };
    ErrorRate {
        substitutions_and_edits: edits,
        reference_len,
        rate,
    }
}

/// Computes normalized Word Error Rate (WER).
pub fn compute_wer(reference: &str, hypothesis: &str) -> ErrorRate {
    let ref_tokens = normalize_for_wer(reference);
    let hyp_tokens = normalize_for_wer(hypothesis);
    let edits = levenshtein_distance(&ref_tokens, &hyp_tokens);
    error_rate_from_counts(edits, ref_tokens.len())
}

/// Computes case- and punctuation-sensitive Word Error Rate (WER).
pub fn compute_raw_wer(reference: &str, hypothesis: &str) -> ErrorRate {
    let ref_tokens = tokenize_raw(reference);
    let hyp_tokens = tokenize_raw(hypothesis);
    let edits = levenshtein_distance(&ref_tokens, &hyp_tokens);
    error_rate_from_counts(edits, ref_tokens.len())
}

/// Computes normalized Character Error Rate (CER) over Unicode scalar values,
/// joining normalized tokens with single spaces.
pub fn compute_cer(reference: &str, hypothesis: &str) -> ErrorRate {
    let ref_chars: Vec<char> = normalize_for_wer(reference).join(" ").chars().collect();
    let hyp_chars: Vec<char> = normalize_for_wer(hypothesis).join(" ").chars().collect();
    let edits = levenshtein_distance(&ref_chars, &hyp_chars);
    error_rate_from_counts(edits, ref_chars.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_matching_en_and_ru_text_with_punctuation_and_yo_when_wer_computed_then_zero() {
        assert_eq!(
            normalize_for_wer("Всё идёт хорошо, team!"),
            vec!["все", "идет", "хорошо", "team"]
        );
        let en = compute_wer(
            "Let's check the SQLite migration, please.",
            "let's check the sqlite migration please",
        );
        assert_eq!(en.substitutions_and_edits, 0);
        assert_eq!(en.rate, 0.0);

        let ru = compute_wer(
            "Всё верно: мы запустим релиз в пятницу!",
            "все верно мы запустим релиз в пятницу",
        );
        assert_eq!(ru.substitutions_and_edits, 0);
        assert_eq!(ru.rate, 0.0);
    }

    #[test]
    fn given_edits_on_mixed_en_ru_text_when_wer_and_cer_computed_then_matches_exact_distance() {
        let wer = compute_wer(
            "давайте проверим sqlite migration сегодня",
            "давайте проверим сиквел migration завтра вечером",
        );
        assert_eq!(wer.reference_len, 5);
        assert_eq!(wer.substitutions_and_edits, 3);
        assert!((wer.rate - 0.6).abs() < 1e-9);

        let raw = compute_raw_wer("Hello, world!", "hello world");
        assert_eq!(raw.reference_len, 2);
        assert_eq!(raw.substitutions_and_edits, 2);
        assert!((raw.rate - 1.0).abs() < 1e-9);

        let cer = compute_cer("кошка", "ложка");
        assert_eq!(cer.reference_len, 5);
        assert_eq!(cer.substitutions_and_edits, 2);
        assert!((cer.rate - 0.4).abs() < 1e-9);
    }

    #[test]
    fn given_silence_reference_when_hypothesis_empty_or_hallucinated_then_reports_expected_rate() {
        let clean = compute_wer("", "   ");
        assert_eq!(clean.substitutions_and_edits, 0);
        assert_eq!(clean.reference_len, 0);
        assert_eq!(clean.rate, 0.0);

        let hall = compute_wer("", "thank you for watching");
        assert_eq!(hall.substitutions_and_edits, 4);
        assert_eq!(hall.reference_len, 0);
        assert!((hall.rate - 1.0).abs() < 1e-9);
    }

    #[test]
    fn given_hyphenated_words_when_normalized_then_splits_cleanly() {
        assert_eq!(
            normalize_for_wer("real-time speech-to-text"),
            vec!["real", "time", "speech", "to", "text"]
        );
    }
}
