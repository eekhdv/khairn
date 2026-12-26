use khairn_domain::{DocumentChunk, SourceId};

use crate::chunker::chunk_text_content;

fn unfold_ics_lines(raw: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let trimmed_cr = line.strip_suffix('\r').unwrap_or(line);
        if let Some(rest) = trimmed_cr
            .strip_prefix(' ')
            .or_else(|| trimmed_cr.strip_prefix('\t'))
        {
            if let Some(last) = lines.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        lines.push(trimmed_cr.to_owned());
    }
    lines
}

fn unescape_ics_value(value: &str) -> String {
    value
        .replace("\\n", " ")
        .replace("\\N", " ")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

fn field_value<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let (key_part, value) = line.split_once(':')?;
    let base_key = key_part.split(';').next().unwrap_or(key_part);
    if base_key.eq_ignore_ascii_case(name) {
        Some(value.trim())
    } else {
        None
    }
}

pub fn extract_ics_events(raw: &str) -> String {
    let mut blocks = Vec::new();
    let mut in_event = false;
    let mut summary: Option<String> = None;
    let mut dtstart: Option<String> = None;
    let mut dtend: Option<String> = None;
    let mut location: Option<String> = None;
    let mut description: Option<String> = None;

    for line in unfold_ics_lines(raw) {
        let upper = line.trim().to_ascii_uppercase();
        if upper == "BEGIN:VEVENT" {
            in_event = true;
            summary = None;
            dtstart = None;
            dtend = None;
            location = None;
            description = None;
            continue;
        }
        if upper == "END:VEVENT" && in_event {
            in_event = false;
            let mut parts = Vec::new();
            if let Some(s) = summary.take() {
                parts.push(format!("Event: {s}"));
            }
            if let Some(st) = dtstart.take() {
                parts.push(format!("Start: {st}"));
            }
            if let Some(en) = dtend.take() {
                parts.push(format!("End: {en}"));
            }
            if let Some(loc) = location.take() {
                parts.push(format!("Location: {loc}"));
            }
            if let Some(desc) = description.take() {
                parts.push(format!("Details: {desc}"));
            }
            if !parts.is_empty() {
                blocks.push(parts.join(" | "));
            }
            continue;
        }
        if !in_event {
            continue;
        }
        if let Some(val) = field_value(&line, "SUMMARY") {
            summary = Some(unescape_ics_value(val));
        } else if let Some(val) = field_value(&line, "DTSTART") {
            dtstart = Some(val.to_owned());
        } else if let Some(val) = field_value(&line, "DTEND") {
            dtend = Some(val.to_owned());
        } else if let Some(val) = field_value(&line, "LOCATION") {
            location = Some(unescape_ics_value(val));
        } else if let Some(val) = field_value(&line, "DESCRIPTION") {
            description = Some(unescape_ics_value(val));
        }
    }

    blocks.join("\n\n")
}

pub fn parse_ics_chunks(source_id: &SourceId, raw: &str) -> Vec<DocumentChunk> {
    let text = extract_ics_events(raw);
    chunk_text_content(source_id, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_ics_with_folded_lines_when_parsed_then_extracts_vevent_fields() {
        let ics = concat!(
            "BEGIN:VCALENDAR\r\n",
            "VERSION:2.0\r\n",
            "BEGIN:VEVENT\r\n",
            "SUMMARY:Q3 Launch Readiness Review\r\n",
            "DTSTART:20260615T140000Z\r\n",
            "LOCATION:Berlin Room\\, Floor 4\r\n",
            "DESCRIPTION:Confirm offline Linux beta and \r\n",
            " signed Flatpak release date.\r\n",
            "END:VEVENT\r\n",
            "END:VCALENDAR\r\n",
        );
        let sid = SourceId::try_from_str("src-ics").unwrap_or_default();
        let chunks = parse_ics_chunks(&sid, ics);
        assert_eq!(chunks.len(), 1);
        assert!(chunks[0].content.contains("Q3 Launch Readiness Review"));
        assert!(chunks[0].content.contains("20260615T140000Z"));
        assert!(chunks[0].content.contains("Berlin Room, Floor 4"));
        assert!(chunks[0].content.contains("signed Flatpak release date."));
    }
}
