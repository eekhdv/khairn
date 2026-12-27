use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::pipewire_probe::probe_linux_audio;

/// Snapshot of macOS CoreAudio Process Tap (`CATapDescription`) and mic availability.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacOsAudioTopology {
    pub default_mic: Option<String>,
    pub system_tap_supported: bool,
    pub macos_version: String,
    pub mic_authorized: bool,
}

/// Cross-platform audio probe summary returned by `khairn probe-audio`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostAudioTopology {
    pub os: String,
    pub backend: String,
    pub default_mic: Option<String>,
    pub default_system_source: Option<String>,
    pub echo_cancel_active: bool,
    pub system_capture_supported: bool,
    pub notes: Option<String>,
}

/// Parses JSON printed by `khairn-audio-tap --mode probe`.
pub fn parse_macos_probe_json(raw: &str) -> Option<MacOsAudioTopology> {
    serde_json::from_str(raw.trim()).ok()
}

/// Locates the `khairn-audio-tap` helper binary safely (skipping symlinks on env override).
pub fn find_audio_tap_binary() -> Option<PathBuf> {
    if let Ok(override_path) = std::env::var("KHAIRN_AUDIO_TAP_BIN") {
        let p = PathBuf::from(override_path.trim());
        if let Ok(meta) = std::fs::symlink_metadata(&p) {
            if meta.is_file() && !meta.file_type().is_symlink() {
                return Some(p);
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("khairn-audio-tap");
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    let workspace_fallback = PathBuf::from("target/khairn-audio-tap");
    if workspace_fallback.is_file() {
        return Some(workspace_fallback);
    }
    None
}

#[cfg(target_os = "macos")]
pub fn probe_macos_audio() -> MacOsAudioTopology {
    use std::process::Command;

    if let Some(bin) = find_audio_tap_binary() {
        if let Ok(out) = Command::new(bin).args(["--mode", "probe"]).output() {
            if out.status.success() {
                if let Ok(text) = String::from_utf8(out.stdout) {
                    if let Some(topo) = parse_macos_probe_json(&text) {
                        return topo;
                    }
                }
            }
        }
    }
    MacOsAudioTopology {
        default_mic: None,
        system_tap_supported: false,
        macos_version: "unknown".to_owned(),
        mic_authorized: false,
    }
}

#[cfg(not(target_os = "macos"))]
pub fn probe_macos_audio() -> MacOsAudioTopology {
    MacOsAudioTopology::default()
}

/// Cross-platform audio topology probe (`PipeWire` on Linux, `CoreAudio Tap` on macOS).
pub fn probe_host_audio() -> HostAudioTopology {
    if cfg!(target_os = "linux") {
        let pw = probe_linux_audio();
        let system_supported = pw.default_sink_monitor.is_some();
        HostAudioTopology {
            os: "linux".to_owned(),
            backend: "pipewire".to_owned(),
            default_mic: pw.default_mic,
            default_system_source: pw.default_sink_monitor,
            echo_cancel_active: pw.echo_cancel_active,
            system_capture_supported: system_supported,
            notes: None,
        }
    } else if cfg!(target_os = "macos") {
        let mac = probe_macos_audio();
        let notes = if find_audio_tap_binary().is_none() {
            Some(
                "khairn-audio-tap helper not found; run ./scripts/build-macos-audio-tap.sh"
                    .to_owned(),
            )
        } else if !mac.system_tap_supported {
            Some("System audio tap requires macOS 14.2 or later.".to_owned())
        } else if !mac.mic_authorized {
            Some(
                "Microphone permission not yet granted (requested when recording starts)."
                    .to_owned(),
            )
        } else {
            None
        };
        HostAudioTopology {
            os: "macos".to_owned(),
            backend: "coreaudio-tap".to_owned(),
            default_mic: mac.default_mic,
            default_system_source: if mac.system_tap_supported {
                Some("CATapDescription (global stereo tap)".to_owned())
            } else {
                None
            },
            echo_cancel_active: false,
            system_capture_supported: mac.system_tap_supported,
            notes,
        }
    } else {
        HostAudioTopology {
            os: std::env::consts::OS.to_owned(),
            backend: "unsupported".to_owned(),
            default_mic: None,
            default_system_source: None,
            echo_cancel_active: false,
            system_capture_supported: false,
            notes: Some(
                "Live capture supports Linux (PipeWire) and macOS 14.2+ (CoreAudio Tap)."
                    .to_owned(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_valid_macos_probe_json_when_parsed_then_extracts_topology() {
        let raw = r#"{"defaultMic":"MacBook Pro Microphone","macosVersion":"15.2.0","micAuthorized":true,"systemTapSupported":true}"#;
        let parsed = parse_macos_probe_json(raw);
        assert_eq!(
            parsed,
            Some(MacOsAudioTopology {
                default_mic: Some("MacBook Pro Microphone".to_owned()),
                system_tap_supported: true,
                macos_version: "15.2.0".to_owned(),
                mic_authorized: true,
            })
        );
        assert_eq!(parse_macos_probe_json("not json"), None);
    }
}
