use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use khairn_domain::CalendarEvent;

use crate::parsers::parse_ics_calendar_events;

pub const MAX_ICS_FILE_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_ICS_FILES: usize = 250;
pub const MAX_ICS_DEPTH: usize = 3;
pub const MAX_LOOPBACK_BYTES: usize = 4 * 1024 * 1024;
pub const MATCH_LEAD_MS: i64 = 10 * 60 * 1_000;
pub const MATCH_LATE_MS: i64 = 30 * 60 * 1_000;
pub const NEXT_CHIP_WINDOW_MS: i64 = 30 * 60 * 1_000;

fn collect_ics_files_inner(
    canonical_root: &Path,
    dir: &Path,
    depth: usize,
    visited: &mut HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if depth > MAX_ICS_DEPTH || out.len() >= MAX_ICS_FILES {
        return Ok(());
    }
    let entries = std::fs::read_dir(dir)
        .map_err(|err| format!("unable to read directory {}: {err}", dir.display()))?;
    for entry in entries.flatten() {
        if out.len() >= MAX_ICS_FILES {
            break;
        }
        let path = entry.path();
        let Ok(link_meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let resolved_path = if link_meta.file_type().is_symlink() {
            let Ok(target) = path.canonicalize() else {
                continue;
            };
            if !target.starts_with(canonical_root) {
                continue;
            }
            target
        } else {
            path.canonicalize().unwrap_or(path)
        };
        let Ok(target_meta) = std::fs::metadata(&resolved_path) else {
            continue;
        };
        if !visited.insert(resolved_path.clone()) {
            continue;
        }
        if target_meta.is_dir() {
            let _ =
                collect_ics_files_inner(canonical_root, &resolved_path, depth + 1, visited, out);
        } else if target_meta.is_file()
            && target_meta.len() <= MAX_ICS_FILE_BYTES
            && resolved_path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("ics"))
        {
            out.push(resolved_path);
        }
    }
    Ok(())
}

/// Collects local `.ics` files under `root`, allowing internal symlinks while blocking escapes and cycles.
pub fn collect_ics_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let canonical_root = root
        .canonicalize()
        .map_err(|err| format!("unable to resolve path {}: {err}", root.display()))?;
    let mut visited = HashSet::new();
    visited.insert(canonical_root.clone());
    let mut files = Vec::new();
    collect_ics_files_inner(
        &canonical_root,
        &canonical_root,
        0,
        &mut visited,
        &mut files,
    )?;
    Ok(files)
}

/// Loads timed calendar events from a local `.ics` file or directory.
pub fn load_ics_path_events(
    raw_path: &str,
    label: &str,
    window_start_ms: i64,
    window_end_ms: i64,
) -> Result<Vec<CalendarEvent>, String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err("Calendar path must not be empty.".to_owned());
    }
    let path = Path::new(trimmed);
    if !path.exists() {
        return Err(format!("Calendar path does not exist: {trimmed}"));
    }
    let files = if path.is_file() {
        let meta = std::fs::metadata(path)
            .map_err(|err| format!("unable to inspect calendar file: {err}"))?;
        if meta.len() > MAX_ICS_FILE_BYTES {
            return Err("Calendar .ics file exceeds the 4 MB safety limit.".to_owned());
        }
        vec![path.to_path_buf()]
    } else if path.is_dir() {
        collect_ics_files(path)?
    } else {
        Vec::new()
    };

    let mut events = Vec::new();
    for file in files {
        if let Ok(raw) = std::fs::read_to_string(&file) {
            events.extend(parse_ics_calendar_events(
                &raw,
                label,
                window_start_ms,
                window_end_ms,
            ));
        }
    }
    Ok(events)
}

fn find_header_split(raw: &[u8]) -> Option<(usize, usize)> {
    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
        return Some((pos, pos + 4));
    }
    if let Some(pos) = raw.windows(2).position(|w| w == b"\n\n") {
        return Some((pos, pos + 2));
    }
    None
}

fn decode_chunked_body(raw: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    loop {
        let rest = &raw[cursor..];
        let (line_end, sep_len) = if let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") {
            (pos, 2)
        } else if let Some(pos) = rest.iter().position(|&b| b == b'\n') {
            (pos, 1)
        } else {
            return Err("Malformed chunked HTTP response from loopback calendar.".to_owned());
        };
        let size_line = std::str::from_utf8(&rest[..line_end])
            .map_err(|_| "Invalid UTF-8 in HTTP chunk size.".to_owned())?;
        let size_token = size_line.split(';').next().unwrap_or("").trim();
        let chunk_len = usize::from_str_radix(size_token, 16)
            .map_err(|_| format!("Invalid HTTP chunk size: {size_token}"))?;
        cursor += line_end + sep_len;
        if chunk_len == 0 {
            break;
        }
        if out.len().saturating_add(chunk_len) > MAX_LOOPBACK_BYTES {
            return Err("Loopback calendar response exceeded 4 MB limit.".to_owned());
        }
        if cursor.saturating_add(chunk_len) > raw.len() {
            return Err("Truncated chunked HTTP response from loopback calendar.".to_owned());
        }
        out.extend_from_slice(&raw[cursor..cursor + chunk_len]);
        cursor += chunk_len;
        if raw[cursor..].starts_with(b"\r\n") {
            cursor += 2;
        } else if raw[cursor..].starts_with(b"\n") {
            cursor += 1;
        }
    }
    Ok(out)
}

fn decode_gzip_body(raw: &[u8]) -> Result<Vec<u8>, String> {
    let decoder = GzDecoder::new(raw);
    let mut limited = decoder.take((MAX_LOOPBACK_BYTES as u64) + 1);
    let mut out = Vec::new();
    limited
        .read_to_end(&mut out)
        .map_err(|err| format!("failed decompressing gzip loopback calendar response: {err}"))?;
    if out.len() > MAX_LOOPBACK_BYTES {
        return Err("Decompressed loopback calendar response exceeded 4 MB limit.".to_owned());
    }
    Ok(out)
}

fn unescape_xml_entities(input: &str) -> String {
    let trimmed = input.trim();
    let inner = trimmed
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"));
    if let Some(cdata) = inner {
        return cdata.to_owned();
    }
    let mut out = String::with_capacity(trimmed.len());
    let mut rest = trimmed;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        let Some(semi) = after_amp.find(';') else {
            out.push('&');
            rest = after_amp;
            continue;
        };
        let entity = &after_amp[..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            "#13" | "#x0d" | "#x0D" | "#xD" | "#xd" => out.push('\r'),
            "#10" | "#x0a" | "#x0A" | "#xA" | "#xa" => out.push('\n'),
            _ => {
                if let Some(hex) = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                {
                    if let Ok(code) = u32::from_str_radix(hex, 16) {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                } else if let Some(dec) = entity.strip_prefix('#') {
                    if let Ok(code) = dec.parse::<u32>() {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                } else {
                    out.push('&');
                    out.push_str(entity);
                    out.push(';');
                }
            }
        }
        rest = &after_amp[semi + 1..];
    }
    out.push_str(rest);
    out
}

/// Extracts and unescapes all `<calendar-data>` (or `<prefix:calendar-data>`) blocks from CalDAV XML.
pub fn extract_caldav_ics_blocks(xml: &str) -> Vec<String> {
    let lower = xml.to_ascii_lowercase();
    let mut blocks = Vec::new();
    let mut cursor = 0usize;

    while let Some(rel_lt) = lower[cursor..].find('<') {
        let tag_start = cursor + rel_lt;
        let Some(rel_gt) = lower[tag_start..].find('>') else {
            break;
        };
        let tag_end = tag_start + rel_gt;
        let tag_content = lower[tag_start + 1..tag_end].trim();
        let is_close = tag_content.starts_with('/');
        let is_self_close = tag_content.ends_with('/');
        if !is_close && !is_self_close {
            let tag_name = tag_content.split_whitespace().next().unwrap_or("");
            let local_name = tag_name.rsplit(':').next().unwrap_or(tag_name);
            if local_name == "calendar-data" {
                let content_start = tag_end + 1;
                let mut search = content_start;
                let mut close_pos = None;
                while let Some(c_rel) = lower[search..].find("</") {
                    let c_start = search + c_rel;
                    let Some(c_gt_rel) = lower[c_start..].find('>') else {
                        break;
                    };
                    let c_end = c_start + c_gt_rel;
                    let c_name = lower[c_start + 2..c_end].trim();
                    let c_local = c_name.rsplit(':').next().unwrap_or(c_name);
                    if c_local == "calendar-data" {
                        close_pos = Some((c_start, c_end + 1));
                        break;
                    }
                    search = c_end + 1;
                }
                if let Some((c_start, next_cursor)) = close_pos {
                    let raw_block = &xml[content_start..c_start];
                    let decoded = unescape_xml_entities(raw_block);
                    if !decoded.trim().is_empty() {
                        blocks.push(decoded);
                    }
                    cursor = next_cursor;
                    continue;
                }
            }
        }
        cursor = tag_end + 1;
    }

    blocks
}

/// Decodes a raw HTTP/1.x loopback response (`200` or `207 Multi-Status`) into `.ics` text.
pub fn decode_http_calendar_body(raw_response: &[u8]) -> Result<String, String> {
    let Some((header_end, body_start)) = find_header_split(raw_response) else {
        return Err("Invalid HTTP response from loopback calendar server.".to_owned());
    };
    let headers = String::from_utf8_lossy(&raw_response[..header_end]);
    let status_line = headers.lines().next().unwrap_or("").trim();
    let status_code = status_line.split_whitespace().nth(1).unwrap_or("");
    if status_code != "200" && status_code != "207" {
        return Err(format!("Local calendar server returned: {status_line}"));
    }

    let mut is_chunked = false;
    let mut is_gzip = false;
    for line in headers.lines().skip(1) {
        if let Some((name, val)) = line.split_once(':') {
            let k = name.trim().to_ascii_lowercase();
            let v = val.trim().to_ascii_lowercase();
            if k == "transfer-encoding" && v.contains("chunked") {
                is_chunked = true;
            } else if k == "content-encoding" && v.contains("gzip") {
                is_gzip = true;
            }
        }
    }

    let mut body_bytes = if is_chunked {
        decode_chunked_body(&raw_response[body_start..])?
    } else {
        raw_response[body_start..].to_vec()
    };
    if is_gzip {
        body_bytes = decode_gzip_body(&body_bytes)?;
    }

    let text = String::from_utf8_lossy(&body_bytes).into_owned();
    if status_code == "207" || text.to_ascii_lowercase().contains("calendar-data>") {
        let blocks = extract_caldav_ics_blocks(&text);
        if !blocks.is_empty() {
            return Ok(blocks.join("\r\n"));
        }
        if status_code == "207" {
            return Err("CalDAV 207 response contained no calendar-data entries.".to_owned());
        }
    }

    Ok(text)
}

/// Matches the best timed calendar event overlapping `now_ms` (`[-10m, +30m]` from start or active).
pub fn find_matching_calendar_event(
    events: &[CalendarEvent],
    now_ms: i64,
) -> Option<&CalendarEvent> {
    events
        .iter()
        .filter(|e| {
            let in_start_window = now_ms >= e.start_ms.saturating_sub(MATCH_LEAD_MS)
                && now_ms <= e.start_ms.saturating_add(MATCH_LATE_MS);
            let in_active_span = now_ms >= e.start_ms.saturating_sub(MATCH_LEAD_MS)
                && now_ms <= e.end_ms.saturating_add(5 * 60 * 1_000);
            in_start_window || in_active_span
        })
        .min_by_key(|e| (now_ms - e.start_ms).abs())
}

/// Finds the soonest timed event currently running or starting within 30 minutes.
pub fn find_next_upcoming_event(events: &[CalendarEvent], now_ms: i64) -> Option<&CalendarEvent> {
    events
        .iter()
        .filter(|e| e.end_ms > now_ms && e.start_ms <= now_ms.saturating_add(NEXT_CHIP_WINDOW_MS))
        .min_by_key(|e| e.start_ms)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::write::GzEncoder;
    use flate2::Compression;

    use super::*;

    const SAMPLE_ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:e1\r\nSUMMARY:Design & Planning\r\nDTSTART:20261231T100000Z\r\nDTEND:20261231T103000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn given_http_200_without_reason_phrase_and_chunked_when_decoded_then_returns_ics() {
        let part1 = &SAMPLE_ICS[..40];
        let part2 = &SAMPLE_ICS[40..];
        let raw = format!(
            "HTTP/1.1 200\r\nTransfer-Encoding: chunked\r\nContent-Type: text/calendar\r\n\r\n{:x}\r\n{part1}\r\n{:x}\r\n{part2}\r\n0\r\n\r\n",
            part1.len(),
            part2.len()
        );
        let Ok(decoded) = decode_http_calendar_body(raw.as_bytes()) else {
            panic!("chunked decode failed");
        };
        assert!(decoded.contains("SUMMARY:Design & Planning"));
    }

    #[test]
    fn given_gzip_http_body_when_decoded_then_decompresses_ics() {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        assert!(enc.write_all(SAMPLE_ICS.as_bytes()).is_ok());
        let Ok(gz) = enc.finish() else {
            panic!("gzip finish failed");
        };

        let mut raw = b"HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\n\r\n".to_vec();
        raw.extend_from_slice(&gz);
        let Ok(decoded) = decode_http_calendar_body(&raw) else {
            panic!("gzip decode failed");
        };
        assert!(decoded.contains("UID:e1"));
    }

    #[test]
    fn given_caldav_207_multistatus_xml_when_decoded_then_extracts_and_unescapes_calendar_data() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<D:multistatus xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:response>
    <D:propstat>
      <D:prop>
        <C:calendar-data>BEGIN:VCALENDAR&#13;&#10;VERSION:2.0&#13;&#10;BEGIN:VEVENT&#13;&#10;UID:c1&#13;&#10;SUMMARY:Q&amp;A &lt;Sync&gt;&#13;&#10;DTSTART:20261231T100000Z&#13;&#10;DTEND:20261231T103000Z&#13;&#10;END:VEVENT&#13;&#10;END:VCALENDAR</C:calendar-data>
      </D:prop>
    </D:propstat>
  </D:response>
</D:multistatus>"#;
        let raw =
            format!("HTTP/1.1 207 Multi-Status\r\nContent-Type: application/xml\r\n\r\n{xml}");
        let Ok(decoded) = decode_http_calendar_body(raw.as_bytes()) else {
            panic!("207 decode failed");
        };
        assert!(decoded.contains("UID:c1"));
        assert!(decoded.contains("SUMMARY:Q&A <Sync>"));
    }

    #[cfg(unix)]
    #[test]
    fn given_internal_and_escaped_symlinks_when_collected_then_allows_internal_only() {
        use std::os::unix::fs::symlink;

        let Ok(root) = tempfile::tempdir() else {
            panic!("root tempdir");
        };
        let Ok(outside) = tempfile::tempdir() else {
            panic!("outside tempdir");
        };
        let sub = root.path().join("sub");
        assert!(std::fs::create_dir_all(&sub).is_ok());

        let real_inside = sub.join("team.ics");
        assert!(std::fs::write(&real_inside, SAMPLE_ICS).is_ok());
        let internal_link = root.path().join("team-link.ics");
        assert!(symlink(&real_inside, &internal_link).is_ok());

        // Self-referential directory cycle must terminate cleanly.
        let cycle_link = sub.join("loop");
        assert!(symlink(root.path(), &cycle_link).is_ok());

        let outside_ics = outside.path().join("secret.ics");
        assert!(std::fs::write(&outside_ics, SAMPLE_ICS).is_ok());
        let escaped_link = root.path().join("escaped.ics");
        assert!(symlink(&outside_ics, &escaped_link).is_ok());

        let Ok(files) = collect_ics_files(root.path()) else {
            panic!("collect failed");
        };
        let Ok(canonical_inside) = real_inside.canonicalize() else {
            panic!("canon inside");
        };
        let Ok(canonical_outside) = outside_ics.canonicalize() else {
            panic!("canon outside");
        };
        assert_eq!(files, vec![canonical_inside]);
        assert!(!files.contains(&canonical_outside));
    }
}
