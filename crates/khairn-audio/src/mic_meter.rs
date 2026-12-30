use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use khairn_domain::AudioError;

/// Parses a JSON line emitted by `khairn-audio-tap --mode mic-meter` into a clamped RMS level.
pub fn parse_mic_meter_line(line: &str) -> Option<f32> {
    let val: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let rms = val.get("micRms")?.as_f64()? as f32;
    if !rms.is_finite() {
        return None;
    }
    Some(rms.clamp(0.0, 1.0))
}

/// Live microphone RMS probe active strictly while `Settings` is open.
/// Stops and reaps its child process immediately on `stop()` or `Drop`.
pub struct MicLevelProbeHandle {
    stop_flag: Arc<AtomicBool>,
    child: Option<Child>,
}

impl MicLevelProbeHandle {
    pub fn start<F>(on_level: F) -> Result<Self, AudioError>
    where
        F: Fn(f32) + Send + 'static,
    {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop_flag);

        #[cfg(target_os = "macos")]
        {
            use std::io::{BufRead, BufReader};

            let bin = crate::macos_probe::find_audio_tap_binary().ok_or_else(|| {
                AudioError::DeviceUnavailable(
                    "khairn-audio-tap helper not found; run ./scripts/build-macos-audio-tap.sh"
                        .to_owned(),
                )
            })?;
            let mut child = Command::new(bin)
                .args(["--mode", "mic-meter"])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|err| {
                    AudioError::DeviceUnavailable(format!("spawn mic-meter failed: {err}"))
                })?;

            let Some(stdout) = child.stdout.take() else {
                let _ = child.kill();
                let _ = child.wait();
                return Err(AudioError::DeviceUnavailable(
                    "mic-meter stdout unavailable".to_owned(),
                ));
            };

            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines() {
                    if worker_stop.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(text) = line else {
                        break;
                    };
                    if let Some(rms) = parse_mic_meter_line(&text) {
                        on_level(rms);
                    }
                }
            });

            Ok(Self {
                stop_flag,
                child: Some(child),
            })
        }

        #[cfg(target_os = "linux")]
        {
            use std::io::Read;

            let mut cmd = Command::new("pw-record");
            cmd.args(["--format", "s16", "--rate", "16000", "--channels", "1", "-"])
                .stdout(Stdio::piped())
                .stderr(Stdio::null());

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(_) => Command::new("parec")
                    .args(["--format=s16le", "--rate=16000", "--channels=1"])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|err| {
                        AudioError::DeviceUnavailable(format!(
                            "neither pw-record nor parec available for mic meter: {err}"
                        ))
                    })?,
            };

            let Some(mut stdout) = child.stdout.take() else {
                let _ = child.kill();
                let _ = child.wait();
                return Err(AudioError::DeviceUnavailable(
                    "mic-meter stdout unavailable".to_owned(),
                ));
            };

            thread::spawn(move || {
                let mut raw = [0u8; 2560]; // ~80ms @ 16kHz s16le mono
                while !worker_stop.load(Ordering::Acquire) {
                    match stdout.read(&mut raw) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let samples: Vec<f32> = raw[..n]
                                .as_chunks::<2>()
                                .0
                                .iter()
                                .map(|pair| {
                                    f32::from(i16::from_le_bytes(*pair)) / f32::from(i16::MAX)
                                })
                                .collect();
                            on_level(crate::ring_buffer::compute_rms(&samples).clamp(0.0, 1.0));
                        }
                    }
                }
            });

            Ok(Self {
                stop_flag,
                child: Some(child),
            })
        }

        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = (worker_stop, on_level);
            let _ = (Command::new, Stdio::null);
            let _ = thread::yield_now;
            Err(AudioError::DeviceUnavailable(
                "live microphone check supports Linux and macOS only".to_owned(),
            ))
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for MicLevelProbeHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_mic_meter_json_line_when_parsed_then_clamps_valid_rms_and_rejects_noise() {
        assert_eq!(parse_mic_meter_line(r#"{"micRms":0.25}"#), Some(0.25));
        assert_eq!(parse_mic_meter_line(r#"{"micRms":1.8}"#), Some(1.0));
        assert_eq!(parse_mic_meter_line(r#"{"micRms":-0.4}"#), Some(0.0));
        assert_eq!(parse_mic_meter_line("not json"), None);
        assert_eq!(parse_mic_meter_line(r#"{"other":0.1}"#), None);
    }
}
