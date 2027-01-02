use std::io::{Read, Write};
use std::net::TcpStream;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use khairn_domain::{CalendarEvent, CalendarSourceConfig, CalendarSourceKind, UserSettings};
use khairn_inference::{parse_loopback_target, LoopbackTarget};
use khairn_rag::{
    decode_http_calendar_body, find_matching_calendar_event, find_next_upcoming_event,
    load_ics_path_events, parse_ics_calendar_events, MAX_LOOPBACK_BYTES,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarUpcomingResponse {
    pub events: Vec<CalendarEvent>,
    pub next_event: Option<CalendarEvent>,
    pub macos_permission: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarSourceValidation {
    pub valid: bool,
    pub event_count: usize,
    pub message: String,
}

fn fetch_http_raw_response<S: Read + Write>(
    stream: &mut S,
    host_header: &str,
    path: &str,
) -> Result<Vec<u8>, String> {
    let req_path = if path.is_empty() { "/" } else { path };
    let request = format!(
        "GET {req_path} HTTP/1.1\r\nHost: {host_header}\r\nConnection: close\r\nAccept: text/calendar, application/xml, text/plain\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|err| format!("failed sending local calendar request: {err}"))?;
    let _ = stream.flush();

    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if buf.len().saturating_add(n) > MAX_LOOPBACK_BYTES {
                    return Err("Loopback calendar response exceeded 4 MB limit.".to_owned());
                }
                buf.extend_from_slice(&chunk[..n]);
            }
            Err(err) => return Err(format!("failed reading local calendar response: {err}")),
        }
    }
    Ok(buf)
}

pub fn load_loopback_calendar_events(
    raw_url: &str,
    label: &str,
    window_start_ms: i64,
    window_end_ms: i64,
) -> Result<Vec<CalendarEvent>, String> {
    let target = parse_loopback_target(raw_url).map_err(|err| err.to_string())?;
    let raw_response = match target {
        LoopbackTarget::Tcp { addr, base_path } => {
            let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
                .map_err(|err| format!("cannot connect to loopback calendar ({addr}): {err}"))?;
            let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
            let host = addr.to_string();
            fetch_http_raw_response(&mut stream, &host, &base_path)?
        }
        LoopbackTarget::Unix { path } => {
            #[cfg(unix)]
            {
                let mut stream = std::os::unix::net::UnixStream::connect(&path)
                    .map_err(|err| format!("cannot connect to local calendar socket: {err}"))?;
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
                fetch_http_raw_response(&mut stream, "localhost", "/")?
            }
            #[cfg(not(unix))]
            {
                let _ = path;
                return Err("Unix socket calendar sources are not supported on this OS.".to_owned());
            }
        }
    };

    let body = decode_http_calendar_body(&raw_response)?;
    Ok(parse_ics_calendar_events(
        &body,
        label,
        window_start_ms,
        window_end_ms,
    ))
}

#[cfg(target_os = "macos")]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HelperCalendarPayload {
    permission: String,
    #[serde(default)]
    events: Vec<CalendarEvent>,
}

#[cfg(target_os = "macos")]
fn find_audio_tap_binary() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("khairn-audio-tap");
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    let dev_candidate = PathBuf::from("target/khairn-audio-tap");
    if dev_candidate.is_file() {
        return Some(dev_candidate);
    }
    None
}

pub fn load_macos_eventkit_events(
    prompt_if_needed: bool,
    window_hours: u16,
) -> (String, Vec<CalendarEvent>, Option<String>) {
    #[cfg(target_os = "macos")]
    {
        let Some(bin) = find_audio_tap_binary() else {
            return (
                "unsupported".to_owned(),
                Vec::new(),
                Some("macOS calendar helper binary (khairn-audio-tap) was not found.".to_owned()),
            );
        };
        let mut cmd = std::process::Command::new(bin);
        cmd.args([
            "--mode",
            "calendar-events",
            "--window-hours",
            &window_hours.max(1).to_string(),
        ]);
        if prompt_if_needed {
            cmd.arg("--prompt");
        }
        match cmd.output() {
            Ok(out) if out.status.success() => {
                match serde_json::from_slice::<HelperCalendarPayload>(&out.stdout) {
                    Ok(parsed) => (parsed.permission, parsed.events, None),
                    Err(err) => (
                        "denied".to_owned(),
                        Vec::new(),
                        Some(format!("Unable to parse macOS Calendar response: {err}")),
                    ),
                }
            }
            Ok(out) => {
                let err_text = String::from_utf8_lossy(&out.stderr).trim().to_owned();
                (
                    "denied".to_owned(),
                    Vec::new(),
                    Some(if err_text.is_empty() {
                        "Unable to read macOS Calendar.".to_owned()
                    } else {
                        err_text
                    }),
                )
            }
            Err(err) => (
                "denied".to_owned(),
                Vec::new(),
                Some(format!("Failed running macOS Calendar helper: {err}")),
            ),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (prompt_if_needed, window_hours);
        ("unsupported".to_owned(), Vec::new(), None)
    }
}

fn read_cached_macos_permission(cache: Option<&Mutex<Option<String>>>) -> String {
    if !cfg!(target_os = "macos") {
        return "unsupported".to_owned();
    }
    cache
        .and_then(|m| m.lock().ok().and_then(|g| g.clone()))
        .unwrap_or_else(|| "notDetermined".to_owned())
}

fn write_cached_macos_permission(cache: Option<&Mutex<Option<String>>>, perm: &str) {
    if let Some(m) = cache {
        if let Ok(mut g) = m.lock() {
            *g = Some(perm.to_owned());
        }
    }
}

pub fn load_upcoming_calendar_events(
    settings: &UserSettings,
    now_ms: i64,
    window_hours: u16,
    prompt_macos: bool,
    permission_cache: Option<&Mutex<Option<String>>>,
) -> CalendarUpcomingResponse {
    let window_start_ms = now_ms.saturating_sub(2 * 3_600_000);
    let window_end_ms = now_ms.saturating_add(i64::from(window_hours.max(1)) * 3_600_000);
    let mut events = Vec::new();
    let mut warnings = Vec::new();

    let macos_enabled = settings
        .calendar_sources
        .iter()
        .any(|s| s.enabled && s.kind == CalendarSourceKind::MacosEventKit);

    let macos_permission = if macos_enabled || prompt_macos {
        let (perm, ek_events, warn) = load_macos_eventkit_events(prompt_macos, window_hours);
        write_cached_macos_permission(permission_cache, &perm);
        events.extend(ek_events);
        if let Some(w) = warn {
            warnings.push(w);
        }
        perm
    } else {
        read_cached_macos_permission(permission_cache)
    };

    for source in settings.calendar_sources.iter().filter(|s| s.enabled) {
        match source.kind {
            CalendarSourceKind::MacosEventKit => {}
            CalendarSourceKind::IcsPath => {
                match load_ics_path_events(
                    &source.path_or_url,
                    &source.label,
                    window_start_ms,
                    window_end_ms,
                ) {
                    Ok(mut list) => events.append(&mut list),
                    Err(err) => warnings.push(err),
                }
            }
            CalendarSourceKind::LoopbackUrl => {
                match load_loopback_calendar_events(
                    &source.path_or_url,
                    &source.label,
                    window_start_ms,
                    window_end_ms,
                ) {
                    Ok(mut list) => events.append(&mut list),
                    Err(err) => warnings.push(err),
                }
            }
        }
    }

    events.sort_by_key(|e| e.start_ms);
    let next_event = find_next_upcoming_event(&events, now_ms).cloned();

    CalendarUpcomingResponse {
        events,
        next_event,
        macos_permission,
        warnings,
    }
}

pub fn match_calendar_event_for_start(
    events: &[CalendarEvent],
    now_ms: i64,
) -> Option<&CalendarEvent> {
    find_matching_calendar_event(events, now_ms)
}

pub fn validate_calendar_source(
    kind: CalendarSourceKind,
    path_or_url: &str,
    now_ms: i64,
) -> CalendarSourceValidation {
    let window_start = now_ms.saturating_sub(24 * 3_600_000);
    let window_end = now_ms.saturating_add(7 * 24 * 3_600_000);
    match kind {
        CalendarSourceKind::IcsPath => {
            match load_ics_path_events(path_or_url, "Local ICS", window_start, window_end) {
                Ok(list) => CalendarSourceValidation {
                    valid: true,
                    event_count: list.len(),
                    message: format!("Found {} upcoming or recent events.", list.len()),
                },
                Err(msg) => CalendarSourceValidation {
                    valid: false,
                    event_count: 0,
                    message: msg,
                },
            }
        }
        CalendarSourceKind::LoopbackUrl => {
            if let Err(err) = parse_loopback_target(path_or_url) {
                return CalendarSourceValidation {
                    valid: false,
                    event_count: 0,
                    message: format!(
                        "Local-only address required (127.0.0.1, ::1, or unix:///): {err}"
                    ),
                };
            }
            match load_loopback_calendar_events(path_or_url, "Loopback", window_start, window_end) {
                Ok(list) => CalendarSourceValidation {
                    valid: true,
                    event_count: list.len(),
                    message: format!("Connected locally. Found {} events.", list.len()),
                },
                Err(msg) => CalendarSourceValidation {
                    valid: false,
                    event_count: 0,
                    message: msg,
                },
            }
        }
        CalendarSourceKind::MacosEventKit => {
            let (perm, list, warn) = load_macos_eventkit_events(false, 24);
            CalendarSourceValidation {
                valid: perm == "authorized",
                event_count: list.len(),
                message: warn.unwrap_or_else(|| format!("macOS Calendar status: {perm}")),
            }
        }
    }
}

/// Validates that any `LoopbackUrl` calendar source obeys the Zero-Cloud Network Law.
pub fn validate_calendar_source_configs(sources: &[CalendarSourceConfig]) -> Result<(), String> {
    for src in sources {
        if src.kind == CalendarSourceKind::LoopbackUrl {
            parse_loopback_target(&src.path_or_url).map_err(|_| {
                format!(
                    "Only local loopback calendar URLs (127.0.0.1, ::1, or unix:///) are allowed: {}",
                    src.path_or_url
                )
            })?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event(uid: &str, title: &str, start_ms: i64, end_ms: i64) -> CalendarEvent {
        CalendarEvent {
            uid: uid.to_owned(),
            title: title.to_owned(),
            start_ms,
            end_ms,
            attendees: vec!["Alex".to_owned()],
            location: None,
            source_label: "Local".to_owned(),
        }
    }

    #[test]
    fn given_remote_caldav_url_when_validated_then_hard_rejects() {
        let bad = validate_calendar_source(
            CalendarSourceKind::LoopbackUrl,
            "https://caldav.icloud.com/calendar.ics",
            1_000_000,
        );
        assert!(!bad.valid);
        assert!(bad.message.contains("Local-only"));

        let cfg = CalendarSourceConfig {
            id: "c1".to_owned(),
            kind: CalendarSourceKind::LoopbackUrl,
            label: "Remote".to_owned(),
            path_or_url: "https://calendar.google.com/ical".to_owned(),
            enabled: true,
        };
        assert!(validate_calendar_source_configs(&[cfg]).is_err());
    }

    #[test]
    fn given_macos_eventkit_disabled_when_listing_then_uses_cached_permission_without_spawn() {
        let settings = UserSettings::default();
        let cache = Mutex::new(Some("denied".to_owned()));
        let resp = load_upcoming_calendar_events(&settings, 1_000_000, 24, false, Some(&cache));
        if cfg!(target_os = "macos") {
            assert_eq!(resp.macos_permission, "denied");
        } else {
            assert_eq!(resp.macos_permission, "unsupported");
        }
        assert!(resp.events.is_empty());
        assert!(resp.warnings.is_empty());
    }

    #[test]
    fn given_events_around_now_when_matching_then_picks_closest_and_hides_far_events() {
        let now = 1_000_000_000i64;
        let far = sample_event(
            "far",
            "Later Meeting",
            now + 90 * 60_000,
            now + 120 * 60_000,
        );
        let soon = sample_event("soon", "Design Sync", now + 8 * 60_000, now + 38 * 60_000);
        let events = vec![soon.clone(), far];

        assert_eq!(match_calendar_event_for_start(&events, now), Some(&soon));
        assert_eq!(find_next_upcoming_event(&events, now), Some(&soon));
    }
}
