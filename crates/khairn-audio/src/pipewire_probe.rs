use serde::{Deserialize, Serialize};

/// Snapshot of Linux PipeWire / PulseAudio dual-channel sources detected on the host.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipeWireTopology {
    pub default_mic: Option<String>,
    pub default_sink_monitor: Option<String>,
    pub echo_cancel_active: bool,
}

/// Parses `pactl list short sources` output into a `PipeWireTopology`.
pub fn parse_pactl_sources(output: &str) -> PipeWireTopology {
    let mut topology = PipeWireTopology::default();
    for line in output.lines() {
        let mut fields = line.split_whitespace();
        let _id = fields.next();
        let Some(name) = fields.next() else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if lower.contains("echo-cancel") || lower.contains("echo_cancel") {
            topology.echo_cancel_active = true;
            continue;
        }
        if name.ends_with(".monitor") {
            if topology.default_sink_monitor.is_none() {
                topology.default_sink_monitor = Some(name.to_owned());
            }
        } else if topology.default_mic.is_none() {
            topology.default_mic = Some(name.to_owned());
        }
    }
    topology
}

/// Parses `wpctl status` output into a `PipeWireTopology`.
pub fn parse_wpctl_status(output: &str) -> PipeWireTopology {
    let mut topology = PipeWireTopology::default();
    let mut section = "";

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.contains("Sinks:") {
            section = "sinks";
            continue;
        }
        if trimmed.contains("Sources:") {
            section = "sources";
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("echo-cancel") || lower.contains("echo_cancel") {
            topology.echo_cancel_active = true;
        }
        if let Some(after_star) = trimmed.split('*').nth(1) {
            let clean = after_star
                .split('[')
                .next()
                .unwrap_or("")
                .trim()
                .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c.is_whitespace())
                .trim();
            if clean.is_empty() {
                continue;
            }
            if section == "sinks" && topology.default_sink_monitor.is_none() {
                topology.default_sink_monitor = Some(format!("{clean}.monitor"));
            } else if section == "sources" && topology.default_mic.is_none() {
                topology.default_mic = Some(clean.to_owned());
            }
        }
    }
    topology
}

/// Probes the local host for PipeWire/PulseAudio sources without spawning shells.
#[cfg(target_os = "linux")]
pub fn probe_linux_audio() -> PipeWireTopology {
    use std::process::Command;

    if let Ok(output) = Command::new("pactl")
        .args(["list", "short", "sources"])
        .output()
    {
        if output.status.success() {
            if let Ok(text) = String::from_utf8(output.stdout) {
                return parse_pactl_sources(&text);
            }
        }
    }
    if let Ok(output) = Command::new("wpctl").arg("status").output() {
        if output.status.success() {
            if let Ok(text) = String::from_utf8(output.stdout) {
                return parse_wpctl_status(&text);
            }
        }
    }
    PipeWireTopology::default()
}

/// Returns an empty topology on non-Linux hosts where PipeWire is unavailable.
#[cfg(not(target_os = "linux"))]
pub fn probe_linux_audio() -> PipeWireTopology {
    PipeWireTopology::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_pactl_sources_output_when_parsed_then_detects_mic_monitor_and_echo_cancel() {
        let sample = "\
42\talsa_output.pci-0000_00_1f.3.analog-stereo.monitor\tPipeWire\ts32le 2ch 48000Hz\tRUNNING
43\talsa_input.pci-0000_00_1f.3.analog-stereo\tPipeWire\ts32le 2ch 48000Hz\tRUNNING
58\techo-cancel-source\tPipeWire\tfloat32le 2ch 48000Hz\tIDLE
";
        let topo = parse_pactl_sources(sample);
        assert_eq!(
            topo.default_mic.as_deref(),
            Some("alsa_input.pci-0000_00_1f.3.analog-stereo")
        );
        assert_eq!(
            topo.default_sink_monitor.as_deref(),
            Some("alsa_output.pci-0000_00_1f.3.analog-stereo.monitor")
        );
        assert!(topo.echo_cancel_active);
    }

    #[test]
    fn given_wpctl_status_output_when_parsed_then_detects_defaults_and_monitor() {
        let sample = "\
Audio
 ├─ Sinks:
 │  *   47. Built-in Audio Analog Stereo [vol: 0.70]
 │
 ├─ Sources:
 │  *   48. Built-in Audio Analog Stereo [vol: 1.00]
 │      61. module-echo-cancel source [vol: 1.00]
";
        let topo = parse_wpctl_status(sample);
        assert_eq!(
            topo.default_mic.as_deref(),
            Some("Built-in Audio Analog Stereo")
        );
        assert_eq!(
            topo.default_sink_monitor.as_deref(),
            Some("Built-in Audio Analog Stereo.monitor")
        );
        assert!(topo.echo_cancel_active);
    }
}
