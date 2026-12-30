use std::sync::{Arc, Mutex};

use khairn_domain::{ActiveAudioClient, CallDetectorPort, DetectedCall, WatchedAppRule};

const SELF_TOKENS: &[&str] = &[
    "khairn",
    "khairn-desktop",
    "khairn-audio-tap",
    "pw-record",
    "parec",
    "dev.khairn.app",
];

const MEDIA_ONLY_TOKENS: &[&str] = &[
    "spotify",
    "vlc",
    "mpv",
    "apple music",
    "com.apple.music",
    "quicktime",
    "rhythmbox",
    "amberol",
    "podcasts",
    "com.apple.podcasts",
];

/// Returns `true` when an audio client belongs to Khairn or its capture helpers.
pub fn is_self_audio_client(client: &ActiveAudioClient, self_pid: u32) -> bool {
    if self_pid > 0 && client.pid == Some(self_pid) {
        return true;
    }
    let app_lower = client.bundle_or_app_id.to_ascii_lowercase();
    let proc_lower = client.process_name.to_ascii_lowercase();
    SELF_TOKENS
        .iter()
        .any(|tok| app_lower.contains(tok) || proc_lower.contains(tok))
}

/// Returns `true` for playback-only streams or known media players without an active mic stream.
pub fn is_media_only_client(client: &ActiveAudioClient) -> bool {
    if !client.is_input_active {
        return true;
    }
    let app_lower = client.bundle_or_app_id.to_ascii_lowercase();
    let proc_lower = client.process_name.to_ascii_lowercase();
    MEDIA_ONLY_TOKENS
        .iter()
        .any(|tok| app_lower.contains(tok) || proc_lower.contains(tok))
}

fn match_builtin_app(client: &ActiveAudioClient) -> Option<(&'static str, &'static str)> {
    let app_lower = client.bundle_or_app_id.to_ascii_lowercase();
    let proc_lower = client.process_name.to_ascii_lowercase();
    let media_lower = client
        .media_name
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();

    let hay_has = |tokens: &[&str]| {
        tokens
            .iter()
            .any(|t| app_lower.contains(t) || proc_lower.contains(t))
    };

    if hay_has(&["us.zoom.xos", "us.zoom.zoom", "zoom.us", "zoom"]) {
        return Some(("zoom", "Zoom"));
    }
    if hay_has(&[
        "com.microsoft.teams",
        "com.microsoft.teams2",
        "ms-teams",
        "teams",
    ]) {
        return Some(("teams", "Teams"));
    }
    if hay_has(&["com.tinyspeck.slackmacgap", "com.slack.slack", "slack"]) {
        return Some(("slack", "Slack"));
    }
    if hay_has(&[
        "com.hnc.discord",
        "com.discordapp.discord",
        "discord",
        "vesktop",
        "webcord",
    ]) {
        return Some(("discord", "Discord"));
    }
    if hay_has(&[
        "google chrome",
        "com.google.chrome",
        "chromium",
        "brave",
        "firefox",
        "org.mozilla.firefox",
        "safari",
        "com.apple.safari",
        "webkit",
        "company.thebrowser.browser",
        "vivaldi",
        "msedge",
        "microsoft edge",
        "zen",
        "opera",
    ]) {
        let label = if media_lower.contains("google meet") || media_lower.contains("meet.google") {
            "Google Meet"
        } else if media_lower.contains("zoom") {
            "Zoom"
        } else if media_lower.contains("teams") {
            "Teams"
        } else if media_lower.contains("huddle") {
            "Slack Huddle"
        } else {
            "Browser call"
        };
        return Some(("browser", label));
    }
    None
}

fn match_custom_rule(client: &ActiveAudioClient, rule: &WatchedAppRule) -> bool {
    if !rule.is_custom || !rule.enabled {
        return false;
    }
    let id_needle = rule.id.trim().to_ascii_lowercase();
    let label_needle = rule.label.trim().to_ascii_lowercase();
    if id_needle.is_empty() && label_needle.is_empty() {
        return false;
    }
    let app_lower = client.bundle_or_app_id.to_ascii_lowercase();
    let proc_lower = client.process_name.to_ascii_lowercase();
    let media_lower = client
        .media_name
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();

    let matches_needle = |needle: &str| {
        !needle.is_empty()
            && (app_lower.contains(needle)
                || proc_lower.contains(needle)
                || media_lower.contains(needle))
    };
    matches_needle(&id_needle) || matches_needle(&label_needle)
}

/// Evaluates active OS audio stream metadata against watched app rules and suppression state.
/// Prefers dedicated call apps over generic browser matches when both are active.
pub fn match_watched_call(
    clients: &[ActiveAudioClient],
    rules: &[WatchedAppRule],
    suppressed: &[String],
    self_pid: u32,
) -> Option<DetectedCall> {
    let mut browser_candidate: Option<DetectedCall> = None;

    for client in clients {
        if is_self_audio_client(client, self_pid) || !client.is_input_active {
            continue;
        }

        // Check explicit custom rules first (allows watching custom Flatpaks or media-named tools).
        if let Some(custom) = rules.iter().find(|r| match_custom_rule(client, r)) {
            if suppressed
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&custom.id))
            {
                continue;
            }
            return Some(DetectedCall {
                app_id: custom.id.clone(),
                app_label: custom.label.clone(),
                process_name: client.process_name.clone(),
                pid: client.pid,
            });
        }

        if is_media_only_client(client) {
            continue;
        }

        if let Some((rule_id, label)) = match_builtin_app(client) {
            let is_enabled = rules
                .iter()
                .find(|r| r.id.eq_ignore_ascii_case(rule_id))
                .is_some_and(|r| r.enabled);
            let is_suppressed = suppressed.iter().any(|s| s.eq_ignore_ascii_case(rule_id));
            if !is_enabled || is_suppressed {
                continue;
            }
            let call = DetectedCall {
                app_id: rule_id.to_owned(),
                app_label: label.to_owned(),
                process_name: client.process_name.clone(),
                pid: client.pid,
            };
            if rule_id == "browser" {
                if browser_candidate.is_none() {
                    browser_candidate = Some(call);
                }
            } else {
                return Some(call);
            }
        }
    }

    browser_candidate
}

/// Parses `pw-dump` JSON output into active audio stream metadata entries.
pub fn parse_pw_dump_clients(json: &str) -> Vec<ActiveAudioClient> {
    let Ok(serde_json::Value::Array(nodes)) = serde_json::from_str::<serde_json::Value>(json)
    else {
        return Vec::new();
    };
    let mut clients = Vec::new();
    for node in nodes {
        let node_type = node.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if node_type != "PipeWire:Interface:Node" {
            continue;
        }
        let Some(info) = node.get("info") else {
            continue;
        };
        let state = info.get("state").and_then(|v| v.as_str()).unwrap_or("");
        if state != "running" {
            continue;
        }
        let Some(props) = info.get("props") else {
            continue;
        };
        let media_class = props
            .get("media.class")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let is_input_active = media_class == "Stream/Input/Audio";
        let is_output_active = media_class == "Stream/Output/Audio";
        if !is_input_active && !is_output_active {
            continue;
        }

        let pid = props
            .get("application.process.id")
            .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
            .and_then(|n| u32::try_from(n).ok());
        let portal_app_id = props
            .get("pipewire.access.portal.app_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let binary = props
            .get("application.process.binary")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let app_name = props
            .get("application.name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let media_name = props
            .get("media.name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let bundle_or_app_id = if !portal_app_id.trim().is_empty() {
            portal_app_id.trim().to_owned()
        } else if !binary.trim().is_empty() {
            binary.trim().to_owned()
        } else {
            app_name.trim().to_owned()
        };
        let process_name = if !app_name.trim().is_empty() {
            app_name.trim().to_owned()
        } else if !binary.trim().is_empty() {
            binary.trim().to_owned()
        } else {
            bundle_or_app_id.clone()
        };

        if bundle_or_app_id.is_empty() && process_name.is_empty() {
            continue;
        }
        clients.push(ActiveAudioClient {
            pid,
            bundle_or_app_id,
            process_name,
            media_name,
            is_input_active,
            is_output_active,
        });
    }
    clients
}

fn parse_pactl_prop_value(line: &str) -> Option<String> {
    let (_k, raw_val) = line.split_once('=')?;
    let trimmed = raw_val.trim().trim_matches('"').trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Parses `pactl list source-outputs` text output into uncorked input stream entries.
pub fn parse_pactl_source_outputs(text: &str) -> Vec<ActiveAudioClient> {
    let mut clients = Vec::new();
    let mut in_block = false;
    let mut corked = false;
    let mut pid: Option<u32> = None;
    let mut app_id = String::new();
    let mut app_name = String::new();
    let mut binary = String::new();
    let mut media_name: Option<String> = None;

    let flush = |out: &mut Vec<ActiveAudioClient>,
                 in_blk: bool,
                 is_corked: bool,
                 pid_val: Option<u32>,
                 id_val: &str,
                 name_val: &str,
                 bin_val: &str,
                 media_val: &Option<String>| {
        if !in_blk || is_corked {
            return;
        }
        let bundle_or_app_id = if !id_val.is_empty() {
            id_val.to_owned()
        } else if !bin_val.is_empty() {
            bin_val.to_owned()
        } else {
            name_val.to_owned()
        };
        let process_name = if !name_val.is_empty() {
            name_val.to_owned()
        } else if !bin_val.is_empty() {
            bin_val.to_owned()
        } else {
            bundle_or_app_id.clone()
        };
        if !bundle_or_app_id.is_empty() || !process_name.is_empty() {
            out.push(ActiveAudioClient {
                pid: pid_val,
                bundle_or_app_id,
                process_name,
                media_name: media_val.clone(),
                is_input_active: true,
                is_output_active: false,
            });
        }
    };

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Source Output #") {
            flush(
                &mut clients,
                in_block,
                corked,
                pid,
                &app_id,
                &app_name,
                &binary,
                &media_name,
            );
            in_block = true;
            corked = false;
            pid = None;
            app_id.clear();
            app_name.clear();
            binary.clear();
            media_name = None;
            continue;
        }
        if !in_block {
            continue;
        }
        if let Some(val) = trimmed.strip_prefix("Corked:") {
            corked = val.trim().eq_ignore_ascii_case("yes");
        } else if trimmed.starts_with("application.process.id") {
            pid = parse_pactl_prop_value(trimmed).and_then(|s| s.parse::<u32>().ok());
        } else if trimmed.starts_with("application.id")
            || trimmed.starts_with("pipewire.access.portal.app_id")
        {
            if let Some(v) = parse_pactl_prop_value(trimmed) {
                app_id = v;
            }
        } else if trimmed.starts_with("application.process.binary") {
            if let Some(v) = parse_pactl_prop_value(trimmed) {
                binary = v;
            }
        } else if trimmed.starts_with("application.name") {
            if let Some(v) = parse_pactl_prop_value(trimmed) {
                app_name = v;
            }
        } else if trimmed.starts_with("media.name") {
            media_name = parse_pactl_prop_value(trimmed);
        }
    }

    flush(
        &mut clients,
        in_block,
        corked,
        pid,
        &app_id,
        &app_name,
        &binary,
        &media_name,
    );
    clients
}

/// Parses JSON printed by `khairn-audio-tap --mode active-clients`.
pub fn parse_macos_active_clients_json(raw: &str) -> Vec<ActiveAudioClient> {
    serde_json::from_str::<Vec<ActiveAudioClient>>(raw.trim()).unwrap_or_default()
}

/// OS-native metadata-only call detector (zero raw audio capture while armed).
#[derive(Debug, Default)]
pub struct SystemCallDetector;

impl SystemCallDetector {
    pub fn new() -> Self {
        Self
    }
}

impl CallDetectorPort for SystemCallDetector {
    fn active_clients(&self) -> Vec<ActiveAudioClient> {
        #[cfg(target_os = "linux")]
        {
            use std::process::Command;

            if let Ok(out) = Command::new("pw-dump").output() {
                if out.status.success() {
                    if let Ok(text) = String::from_utf8(out.stdout) {
                        return parse_pw_dump_clients(&text);
                    }
                }
            }
            if let Ok(out) = Command::new("pactl")
                .args(["list", "source-outputs"])
                .output()
            {
                if out.status.success() {
                    if let Ok(text) = String::from_utf8(out.stdout) {
                        return parse_pactl_source_outputs(&text);
                    }
                }
            }
            Vec::new()
        }
        #[cfg(target_os = "macos")]
        {
            use std::process::Command;

            if let Some(bin) = crate::macos_probe::find_audio_tap_binary() {
                if let Ok(out) = Command::new(bin)
                    .args(["--mode", "active-clients"])
                    .output()
                {
                    if out.status.success() {
                        if let Ok(text) = String::from_utf8(out.stdout) {
                            return parse_macos_active_clients_json(&text);
                        }
                    }
                }
            }
            Vec::new()
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            Vec::new()
        }
    }
}

/// Deterministic mock call detector for offline unit and integration tests.
#[derive(Debug, Clone, Default)]
pub struct MockCallDetector {
    clients: Arc<Mutex<Vec<ActiveAudioClient>>>,
}

impl MockCallDetector {
    pub fn new(initial: Vec<ActiveAudioClient>) -> Self {
        Self {
            clients: Arc::new(Mutex::new(initial)),
        }
    }

    pub fn set_clients(&self, next: Vec<ActiveAudioClient>) {
        if let Ok(mut guard) = self.clients.lock() {
            *guard = next;
        }
    }
}

impl CallDetectorPort for MockCallDetector {
    fn active_clients(&self) -> Vec<ActiveAudioClient> {
        self.clients
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use khairn_domain::default_watched_apps;

    use super::*;

    #[test]
    fn given_pw_dump_output_when_parsed_and_matched_then_ignores_spotify_and_self_and_detects_meet()
    {
        let sample = r#"[
          {
            "type": "PipeWire:Interface:Node",
            "info": {
              "state": "running",
              "props": {
                "media.class": "Stream/Output/Audio",
                "application.process.id": 1001,
                "application.name": "Spotify"
              }
            }
          },
          {
            "type": "PipeWire:Interface:Node",
            "info": {
              "state": "running",
              "props": {
                "media.class": "Stream/Input/Audio",
                "application.process.id": 9999,
                "application.process.binary": "pw-record",
                "application.name": "pw-record"
              }
            }
          },
          {
            "type": "PipeWire:Interface:Node",
            "info": {
              "state": "running",
              "props": {
                "media.class": "Stream/Input/Audio",
                "application.process.id": 2042,
                "application.process.binary": "chrome",
                "application.name": "Google Chrome",
                "media.name": "Google Meet - WebRTC"
              }
            }
          }
        ]"#;

        let clients = parse_pw_dump_clients(sample);
        assert_eq!(clients.len(), 3);
        let rules = default_watched_apps();
        let matched = match_watched_call(&clients, &rules, &[], 5555);
        assert!(matches!(
            matched,
            Some(ref c) if c.app_id == "browser" && c.app_label == "Google Meet" && c.pid == Some(2042)
        ));
    }

    #[test]
    fn given_pactl_source_outputs_when_parsed_then_skips_corked_and_matches_flatpak_slack() {
        let sample = "\
Source Output #11
\tCorked: yes
\tProperties:
\t\tapplication.name = \"Zoom\"
\t\tapplication.process.id = \"300\"
Source Output #12
\tCorked: no
\tProperties:
\t\tpipewire.access.portal.app_id = \"com.slack.Slack\"
\t\tapplication.name = \"Slack\"
\t\tapplication.process.id = \"405\"
";
        let clients = parse_pactl_source_outputs(sample);
        assert_eq!(clients.len(), 1);
        let matched = match_watched_call(&clients, &default_watched_apps(), &[], 1);
        assert!(matches!(
            matched,
            Some(ref c) if c.app_id == "slack" && c.app_label == "Slack"
        ));
    }

    #[test]
    fn given_macos_active_clients_json_when_matched_then_respects_discord_off_and_suppression() {
        let raw = r#"[
          {"pid":120,"bundleOrAppId":"com.spotify.client","processName":"Spotify","mediaName":null,"isInputActive":false,"isOutputActive":true},
          {"pid":220,"bundleOrAppId":"com.hnc.Discord","processName":"Discord","mediaName":null,"isInputActive":true,"isOutputActive":true}
        ]"#;
        let clients = parse_macos_active_clients_json(raw);
        let mut rules = default_watched_apps();
        assert_eq!(match_watched_call(&clients, &rules, &[], 1), None);

        if let Some(discord) = rules.iter_mut().find(|r| r.id == "discord") {
            discord.enabled = true;
        }
        assert!(matches!(
            match_watched_call(&clients, &rules, &[], 1),
            Some(ref c) if c.app_id == "discord"
        ));
        assert_eq!(
            match_watched_call(&clients, &rules, &["discord".to_owned()], 1),
            None
        );
    }

    #[test]
    fn given_custom_rule_when_matching_then_prefers_custom_and_dedicated_over_browser() {
        let clients = vec![
            ActiveAudioClient {
                pid: Some(10),
                bundle_or_app_id: "com.google.Chrome".to_owned(),
                process_name: "Google Chrome".to_owned(),
                media_name: None,
                is_input_active: true,
                is_output_active: true,
            },
            ActiveAudioClient {
                pid: Some(20),
                bundle_or_app_id: "us.zoom.xos".to_owned(),
                process_name: "zoom.us".to_owned(),
                media_name: None,
                is_input_active: true,
                is_output_active: true,
            },
        ];
        let rules = default_watched_apps();
        assert!(matches!(
            match_watched_call(&clients, &rules, &[], 1),
            Some(ref c) if c.app_id == "zoom"
        ));

        let custom_clients = vec![ActiveAudioClient {
            pid: Some(30),
            bundle_or_app_id: "im.riot.Riot".to_owned(),
            process_name: "element-desktop".to_owned(),
            media_name: None,
            is_input_active: true,
            is_output_active: true,
        }];
        let mut custom_rules = default_watched_apps();
        custom_rules.push(WatchedAppRule {
            id: "element-desktop".to_owned(),
            label: "Element".to_owned(),
            enabled: true,
            is_custom: true,
        });
        assert!(matches!(
            match_watched_call(&custom_clients, &custom_rules, &[], 1),
            Some(ref c) if c.app_id == "element-desktop" && c.app_label == "Element"
        ));
    }

    #[test]
    fn given_mock_call_detector_when_updated_then_returns_latest_clients() {
        let detector = MockCallDetector::new(Vec::new());
        assert!(detector.active_clients().is_empty());
        detector.set_clients(vec![ActiveAudioClient {
            pid: Some(42),
            bundle_or_app_id: "us.zoom.xos".to_owned(),
            process_name: "Zoom".to_owned(),
            media_name: None,
            is_input_active: true,
            is_output_active: true,
        }]);
        assert_eq!(detector.active_clients().len(), 1);
    }
}
