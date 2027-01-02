pub fn is_auto_generated_title(title: &str) -> bool {
    let trimmed = title.trim();
    if trimmed.is_empty() || trimmed == "Untitled Meeting" || trimmed == "Untitled Notes" {
        return true;
    }
    // Matches `Zoom · 14:00` or `Browser call · 09:30`.
    if let Some((_, suffix)) = trimmed.rsplit_once(" · ") {
        let bytes = suffix.as_bytes();
        if bytes.len() == 5
            && bytes[2] == b':'
            && bytes[0].is_ascii_digit()
            && bytes[1].is_ascii_digit()
            && bytes[3].is_ascii_digit()
            && bytes[4].is_ascii_digit()
        {
            return true;
        }
    }
    false
}

pub fn format_title_with_app(title: &str, detected_app: Option<&str>) -> String {
    let clean = title.trim();
    if let Some(app_name) = detected_app.map(str::trim).filter(|s| !s.is_empty()) {
        if !clean.to_lowercase().contains(&app_name.to_lowercase()) {
            return format!("{clean} · {app_name}");
        }
    }
    clean.to_owned()
}

pub fn build_stt_context_prompt(
    title: &str,
    attendees: &[String],
    rolling_prompt: &str,
) -> Option<String> {
    let clean_title = title.trim();
    let use_title = !clean_title.is_empty() && clean_title != "Untitled Meeting";
    let clean_attendees = attendees
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .take(8)
        .collect::<Vec<_>>()
        .join(", ");
    let clean_roll = rolling_prompt.trim();

    let mut parts = Vec::new();
    if use_title {
        parts.push(clean_title.to_owned());
    }
    if !clean_attendees.is_empty() {
        parts.push(clean_attendees);
    }
    if !clean_roll.is_empty() {
        parts.push(clean_roll.to_owned());
    }
    if parts.is_empty() {
        return None;
    }
    let combined = parts.join(". ");
    let char_count = combined.chars().count();
    if char_count <= 240 {
        return Some(combined);
    }
    let kept: String = combined
        .chars()
        .rev()
        .take(240)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    Some(kept.trim_start().to_owned())
}

pub fn append_rolling_prompt(rolling: &mut String, segment_text: &str) {
    let trimmed = segment_text.trim();
    if trimmed.is_empty() {
        return;
    }
    if !rolling.is_empty() {
        rolling.push(' ');
    }
    rolling.push_str(trimmed);
    let char_count = rolling.chars().count();
    if char_count > 180 {
        let kept: String = rolling
            .chars()
            .rev()
            .take(180)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        *rolling = kept.trim_start().to_owned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_title_and_rolling_prompt_when_built_then_skips_untitled_and_bounds_length() {
        assert_eq!(build_stt_context_prompt("Untitled Meeting", &[], ""), None);
        assert_eq!(
            build_stt_context_prompt("SQLite migration sync", &[], ""),
            Some("SQLite migration sync".to_owned())
        );
        assert_eq!(
            build_stt_context_prompt("Untitled Meeting", &[], "staging deploy"),
            Some("staging deploy".to_owned())
        );
        assert_eq!(
            build_stt_context_prompt(
                "Release prep",
                &["Alex Mercer".to_owned(), "Sam Rivera".to_owned()],
                "staging deploy"
            ),
            Some("Release prep. Alex Mercer, Sam Rivera. staging deploy".to_owned())
        );
        let long_roll = "a".repeat(300);
        let bounded = build_stt_context_prompt("Title", &[], &long_roll);
        assert_eq!(bounded.as_deref().map(|s| s.chars().count()), Some(240));
        assert!(is_auto_generated_title("Zoom · 14:05"));
        assert!(is_auto_generated_title("Untitled Meeting"));
        assert!(!is_auto_generated_title("Q1 Budget Review"));
    }
}
