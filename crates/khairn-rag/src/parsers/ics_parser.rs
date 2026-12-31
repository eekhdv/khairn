use std::collections::{HashMap, HashSet};

use khairn_domain::{CalendarEvent, DocumentChunk, SourceId};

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

const MS_PER_DAY: i64 = 86_400_000;
const MS_PER_HOUR: i64 = 3_600_000;
const MS_PER_MIN: i64 = 60_000;

fn parse_param_value<'a>(key_part: &'a str, name: &str) -> Option<&'a str> {
    for seg in key_part.split(';').skip(1) {
        if let Some((k, v)) = seg.split_once('=') {
            if k.trim().eq_ignore_ascii_case(name) {
                return Some(v.trim().trim_matches('"'));
            }
        }
    }
    None
}

fn parse_offset_ms(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.len() < 5 {
        return None;
    }
    let sign = match s.as_bytes()[0] {
        b'+' => 1i64,
        b'-' => -1i64,
        _ => return None,
    };
    let hh: i64 = s[1..3].parse().ok()?;
    let mm: i64 = s[3..5].parse().ok()?;
    let ss: i64 = if s.len() >= 7 {
        s[5..7].parse().unwrap_or(0)
    } else {
        0
    };
    Some(sign * (hh * MS_PER_HOUR + mm * MS_PER_MIN + ss * 1_000))
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let d = i64::from(day);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Day of week where 0 = Sunday, 1 = Monday, ..., 6 = Saturday.
fn day_of_week_from_days(days_since_epoch: i64) -> u8 {
    ((days_since_epoch + 4).rem_euclid(7)) as u8
}

fn parse_ics_datetime_ms(
    key_part: &str,
    value: &str,
    tz_offsets: &HashMap<String, i64>,
) -> Option<(i64, bool)> {
    let clean = value.trim();
    if let Some(val_type) = parse_param_value(key_part, "VALUE") {
        if val_type.eq_ignore_ascii_case("DATE") {
            return None;
        }
    }
    // Skip all-day 8-digit dates (`YYYYMMDD`) so holidays never hijack meeting titles.
    if clean.len() == 8 && clean.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if clean.len() < 15 || clean.as_bytes().get(8) != Some(&b'T') {
        return None;
    }
    let year: i64 = clean[0..4].parse().ok()?;
    let month: u32 = clean[4..6].parse().ok()?;
    let day: u32 = clean[6..8].parse().ok()?;
    let hour: i64 = clean[9..11].parse().ok()?;
    let minute: i64 = clean[11..13].parse().ok()?;
    let second: i64 = clean[13..15].parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let local_ms = days * MS_PER_DAY + hour * MS_PER_HOUR + minute * MS_PER_MIN + second * 1_000;
    let is_utc = clean.ends_with('Z') || clean.ends_with('z');
    if is_utc {
        return Some((local_ms, true));
    }
    if let Some(tzid) = parse_param_value(key_part, "TZID") {
        if let Some(&offset_ms) = tz_offsets.get(tzid) {
            return Some((local_ms - offset_ms, false));
        }
    }
    Some((local_ms, false))
}

fn parse_ics_duration_ms(raw: &str) -> Option<i64> {
    let s = raw.trim().to_ascii_uppercase();
    let rest = s.strip_prefix('P')?;
    let mut total = 0i64;
    let mut in_time = false;
    let mut num = String::new();
    for ch in rest.chars() {
        if ch == 'T' {
            in_time = true;
            continue;
        }
        if ch.is_ascii_digit() {
            num.push(ch);
            continue;
        }
        let val: i64 = num.parse().ok()?;
        num.clear();
        match (in_time, ch) {
            (false, 'W') => total = total.saturating_add(val * 7 * MS_PER_DAY),
            (false, 'D') => total = total.saturating_add(val * MS_PER_DAY),
            (true, 'H') => total = total.saturating_add(val * MS_PER_HOUR),
            (true, 'M') => total = total.saturating_add(val * MS_PER_MIN),
            (true, 'S') => total = total.saturating_add(val * 1_000),
            _ => return None,
        }
    }
    (total > 0).then_some(total)
}

fn humanize_mailto(value: &str) -> Option<String> {
    let stripped = value
        .trim()
        .strip_prefix("mailto:")
        .or_else(|| value.trim().strip_prefix("MAILTO:"))
        .unwrap_or(value.trim());
    let local = stripped.split('@').next()?.trim();
    if local.is_empty() {
        return None;
    }
    let words: Vec<String> = local
        .split(['.', '_', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => {
                    let mut out = first.to_uppercase().to_string();
                    out.push_str(&chars.as_str().to_lowercase());
                    out
                }
                None => String::new(),
            }
        })
        .collect();
    let joined = words.join(" ");
    (!joined.is_empty()).then_some(joined)
}

fn parse_attendee_name(key_part: &str, value: &str) -> Option<String> {
    if let Some(cutype) = parse_param_value(key_part, "CUTYPE") {
        let upper = cutype.to_ascii_uppercase();
        if upper == "RESOURCE" || upper == "ROOM" {
            return None;
        }
    }
    if let Some(cn) = parse_param_value(key_part, "CN") {
        let clean = unescape_ics_value(cn).trim().to_owned();
        if !clean.is_empty() && !clean.contains('@') {
            return Some(clean);
        }
        if clean.contains('@') {
            return humanize_mailto(&clean);
        }
    }
    humanize_mailto(value)
}

fn parse_byday(raw: &str) -> Vec<u8> {
    let mut days = Vec::new();
    for token in raw.split(',') {
        let code = token
            .trim()
            .chars()
            .rev()
            .take(2)
            .collect::<String>()
            .chars()
            .rev()
            .collect::<String>()
            .to_ascii_uppercase();
        let dow = match code.as_str() {
            "SU" => Some(0),
            "MO" => Some(1),
            "TU" => Some(2),
            "WE" => Some(3),
            "TH" => Some(4),
            "FR" => Some(5),
            "SA" => Some(6),
            _ => None,
        };
        if let Some(d) = dow {
            if !days.contains(&d) {
                days.push(d);
            }
        }
    }
    days
}

fn expand_rrule_starts(
    start_ms: i64,
    rrule: &str,
    exdates: &HashSet<i64>,
    tz_offsets: &HashMap<String, i64>,
    window_start_ms: i64,
    window_end_ms: i64,
) -> Vec<i64> {
    let mut freq = "";
    let mut interval: i64 = 1;
    let mut count: Option<usize> = None;
    let mut until_ms: Option<i64> = None;
    let mut byday: Vec<u8> = Vec::new();

    for part in rrule.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => freq = v.trim(),
            "INTERVAL" => interval = v.trim().parse::<i64>().unwrap_or(1).max(1),
            "COUNT" => count = v.trim().parse::<usize>().ok(),
            "UNTIL" => {
                until_ms = parse_ics_datetime_ms("UNTIL", v.trim(), tz_offsets).map(|(ms, _)| ms);
            }
            "BYDAY" => byday = parse_byday(v.trim()),
            _ => {}
        }
    }

    let mut out = Vec::new();
    let max_iterations = 400usize;
    let time_of_day = start_ms.rem_euclid(MS_PER_DAY);
    let start_day = start_ms.div_euclid(MS_PER_DAY);
    let start_dow = day_of_week_from_days(start_day);

    match freq.to_ascii_uppercase().as_str() {
        "DAILY" => {
            let mut emitted = 0usize;
            for step in 0..max_iterations {
                let occ = start_ms.saturating_add((step as i64) * interval * MS_PER_DAY);
                if until_ms.is_some_and(|u| occ > u) || occ > window_end_ms {
                    break;
                }
                if count.is_some_and(|c| emitted >= c) {
                    break;
                }
                emitted += 1;
                if occ >= window_start_ms - MS_PER_DAY && !exdates.contains(&occ) {
                    out.push(occ);
                }
            }
        }
        "WEEKLY" => {
            let active_days = if byday.is_empty() {
                vec![start_dow]
            } else {
                byday
            };
            let start_week_sun = start_day - i64::from(start_dow);
            let mut emitted = 0usize;
            'outer: for week in 0..max_iterations {
                let week_base = start_week_sun + (week as i64) * interval * 7;
                for d in 0u8..7u8 {
                    if !active_days.contains(&d) {
                        continue;
                    }
                    let day_num = week_base + i64::from(d);
                    if day_num < start_day {
                        continue;
                    }
                    let occ = day_num * MS_PER_DAY + time_of_day;
                    if until_ms.is_some_and(|u| occ > u) || occ > window_end_ms {
                        break 'outer;
                    }
                    if count.is_some_and(|c| emitted >= c) {
                        break 'outer;
                    }
                    emitted += 1;
                    if occ >= window_start_ms - MS_PER_DAY && !exdates.contains(&occ) {
                        out.push(occ);
                    }
                }
            }
        }
        _ => {
            if !exdates.contains(&start_ms) {
                out.push(start_ms);
            }
        }
    }

    out
}

fn parse_vtimezone_offsets(lines: &[String]) -> HashMap<String, i64> {
    let mut offsets = HashMap::new();
    let mut in_tz = false;
    let mut current_tzid: Option<String> = None;
    let mut current_offset: Option<i64> = None;

    for line in lines {
        let upper = line.trim().to_ascii_uppercase();
        if upper == "BEGIN:VTIMEZONE" {
            in_tz = true;
            current_tzid = None;
            current_offset = None;
            continue;
        }
        if upper == "END:VTIMEZONE" && in_tz {
            if let (Some(id), Some(off)) = (current_tzid.take(), current_offset.take()) {
                offsets.insert(id, off);
            }
            in_tz = false;
            continue;
        }
        if !in_tz {
            continue;
        }
        if let Some(val) = field_value(line, "TZID") {
            current_tzid = Some(val.to_owned());
        } else if let Some(val) = field_value(line, "TZOFFSETTO") {
            if current_offset.is_none() {
                current_offset = parse_offset_ms(val);
            }
        }
    }
    offsets
}

/// Parses RFC 5545 `.ics` text into structured timed `CalendarEvent` records overlapping
/// `[window_start_ms, window_end_ms]`. Skips cancelled and all-day events.
pub fn parse_ics_calendar_events(
    raw: &str,
    source_label: &str,
    window_start_ms: i64,
    window_end_ms: i64,
) -> Vec<CalendarEvent> {
    let lines = unfold_ics_lines(raw);
    let tz_offsets = parse_vtimezone_offsets(&lines);
    let mut events = Vec::new();

    let mut in_event = false;
    let mut uid = String::new();
    let mut summary = String::new();
    let mut location: Option<String> = None;
    let mut cancelled = false;
    let mut start_ms: Option<i64> = None;
    let mut end_ms: Option<i64> = None;
    let mut duration_ms: Option<i64> = None;
    let mut rrule: Option<String> = None;
    let mut exdates: HashSet<i64> = HashSet::new();
    let mut attendees: Vec<String> = Vec::new();

    for line in &lines {
        let upper = line.trim().to_ascii_uppercase();
        if upper == "BEGIN:VEVENT" {
            in_event = true;
            uid.clear();
            summary.clear();
            location = None;
            cancelled = false;
            start_ms = None;
            end_ms = None;
            duration_ms = None;
            rrule = None;
            exdates.clear();
            attendees.clear();
            continue;
        }
        if upper == "END:VEVENT" && in_event {
            in_event = false;
            if cancelled {
                continue;
            }
            let Some(st_ms) = start_ms else {
                continue;
            };
            let clean_title = if summary.trim().is_empty() {
                continue;
            } else {
                summary.trim().to_owned()
            };
            let span_ms = match end_ms {
                Some(en) if en > st_ms => en - st_ms,
                _ => duration_ms.unwrap_or(30 * MS_PER_MIN),
            };
            let starts = match rrule.as_deref() {
                Some(rule) => expand_rrule_starts(
                    st_ms,
                    rule,
                    &exdates,
                    &tz_offsets,
                    window_start_ms,
                    window_end_ms,
                ),
                None => vec![st_ms],
            };
            let base_uid = if uid.is_empty() {
                format!("{clean_title}-{st_ms}")
            } else {
                uid.clone()
            };
            for occ_start in starts {
                let occ_end = occ_start.saturating_add(span_ms);
                if occ_end < window_start_ms || occ_start > window_end_ms {
                    continue;
                }
                let occ_uid = if rrule.is_some() {
                    format!("{base_uid}@{occ_start}")
                } else {
                    base_uid.clone()
                };
                events.push(CalendarEvent {
                    uid: occ_uid,
                    title: clean_title.clone(),
                    start_ms: occ_start,
                    end_ms: occ_end,
                    attendees: attendees.clone(),
                    location: location.clone(),
                    source_label: source_label.to_owned(),
                });
            }
            continue;
        }
        if !in_event {
            continue;
        }
        let Some((key_part, value)) = line.split_once(':') else {
            continue;
        };
        let base_key = key_part
            .split(';')
            .next()
            .unwrap_or(key_part)
            .trim()
            .to_ascii_uppercase();
        match base_key.as_str() {
            "UID" => uid = value.trim().to_owned(),
            "SUMMARY" => summary = unescape_ics_value(value.trim()),
            "LOCATION" => {
                let loc = unescape_ics_value(value.trim());
                if !loc.is_empty() {
                    location = Some(loc);
                }
            }
            "STATUS" => {
                if value.trim().eq_ignore_ascii_case("CANCELLED") {
                    cancelled = true;
                }
            }
            "DTSTART" => {
                start_ms = parse_ics_datetime_ms(key_part, value, &tz_offsets).map(|(ms, _)| ms);
            }
            "DTEND" => {
                end_ms = parse_ics_datetime_ms(key_part, value, &tz_offsets).map(|(ms, _)| ms);
            }
            "DURATION" => duration_ms = parse_ics_duration_ms(value),
            "RRULE" => rrule = Some(value.trim().to_owned()),
            "EXDATE" => {
                for item in value.split(',') {
                    if let Some((ms, _)) = parse_ics_datetime_ms(key_part, item, &tz_offsets) {
                        exdates.insert(ms);
                    }
                }
            }
            "ATTENDEE" | "ORGANIZER" => {
                if let Some(name) = parse_attendee_name(key_part, value) {
                    if !attendees.iter().any(|a| a.eq_ignore_ascii_case(&name)) {
                        attendees.push(name);
                    }
                }
            }
            _ => {}
        }
    }

    events.sort_by_key(|e| e.start_ms);
    events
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

    #[test]
    fn given_ics_with_rrule_exdate_timezone_and_attendees_when_parsed_then_filters_correctly() {
        let ics = concat!(
            "BEGIN:VCALENDAR\r\n",
            "VERSION:2.0\r\n",
            "BEGIN:VTIMEZONE\r\n",
            "TZID:Europe/Berlin\r\n",
            "BEGIN:STANDARD\r\n",
            "TZOFFSETTO:+0100\r\n",
            "END:STANDARD\r\n",
            "END:VTIMEZONE\r\n",
            // All-day holiday must be skipped.
            "BEGIN:VEVENT\r\n",
            "UID:holiday-1\r\n",
            "SUMMARY:New Year Holiday\r\n",
            "DTSTART;VALUE=DATE:20261231\r\n",
            "END:VEVENT\r\n",
            // Cancelled event must be skipped.
            "BEGIN:VEVENT\r\n",
            "UID:cancel-1\r\n",
            "SUMMARY:Cancelled Sync\r\n",
            "STATUS:CANCELLED\r\n",
            "DTSTART:20261231T100000Z\r\n",
            "DTEND:20261231T103000Z\r\n",
            "END:VEVENT\r\n",
            // Weekly recurring standup with VTIMEZONE, EXDATE, attendees, and room exclusion.
            "BEGIN:VEVENT\r\n",
            "UID:standup-1\r\n",
            "SUMMARY:Team Standup\r\n",
            "DTSTART;TZID=Europe/Berlin:20261224T110000\r\n",
            "DURATION:PT30M\r\n",
            "RRULE:FREQ=WEEKLY;INTERVAL=1;COUNT=4\r\n",
            "EXDATE;TZID=Europe/Berlin:20261231T110000\r\n",
            "ORGANIZER;CN=Alex Mercer:mailto:alex@example.com\r\n",
            "ATTENDEE;CN=Sam Rivera:mailto:sam@example.com\r\n",
            "ATTENDEE;CUTYPE=ROOM;CN=Conf Room A:mailto:room@example.com\r\n",
            "ATTENDEE:mailto:pat.kim@example.com\r\n",
            "END:VEVENT\r\n",
            // Single UTC meeting inside window.
            "BEGIN:VEVENT\r\n",
            "UID:design-1\r\n",
            "SUMMARY:Design Review\r\n",
            "DTSTART:20261231T140000Z\r\n",
            "DTEND:20261231T144500Z\r\n",
            "ATTENDEE;CN=Alex Mercer:mailto:alex@example.com\r\n",
            "END:VEVENT\r\n",
            "END:VCALENDAR\r\n",
        );

        let win_start = parse_ics_datetime_ms("DTSTART", "20261230T000000Z", &HashMap::new())
            .map(|(ms, _)| ms)
            .unwrap_or(0);
        let win_end = parse_ics_datetime_ms("DTSTART", "20270110T000000Z", &HashMap::new())
            .map(|(ms, _)| ms)
            .unwrap_or(0);

        let events = parse_ics_calendar_events(ics, "Work ICS", win_start, win_end);
        assert_eq!(events.len(), 2);

        assert_eq!(events[0].title, "Design Review");
        assert_eq!(events[0].end_ms - events[0].start_ms, 45 * MS_PER_MIN);
        assert_eq!(events[0].attendees, vec!["Alex Mercer"]);

        // 2026-12-31 was excluded by EXDATE; next occurrence is 2027-01-07 10:00Z (11:00+01:00).
        assert_eq!(events[1].title, "Team Standup");
        assert_eq!(events[1].end_ms - events[1].start_ms, 30 * MS_PER_MIN);
        assert_eq!(
            events[1].attendees,
            vec!["Alex Mercer", "Sam Rivera", "Pat Kim"]
        );
    }
}
