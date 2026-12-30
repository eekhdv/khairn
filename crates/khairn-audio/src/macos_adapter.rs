#[cfg(target_os = "macos")]
use std::io::Read;
#[cfg(target_os = "macos")]
use std::process::{Child, Command, Stdio};
#[cfg(target_os = "macos")]
use std::sync::mpsc::{self, Receiver};
#[cfg(target_os = "macos")]
use std::thread;
#[cfg(target_os = "macos")]
use std::time::Instant;

use khairn_domain::{AudioCapturePort, AudioError, AudioFrame, AudioLevels, CaptureMode, Speaker};

#[cfg(target_os = "macos")]
use crate::macos_probe::find_audio_tap_binary;
#[cfg(target_os = "macos")]
use crate::ring_buffer::{compute_rms, detect_echo_risk};

pub const MAX_TAGGED_FRAME_BYTES: usize = 65_536;

/// Decodes a tagged PCM frame emitted by `khairn-audio-tap`:
/// `[channel: u8 (0=SelfUser, 1=RemoteParticipants)] [byte_len: u32 LE] [pcm16le bytes]`.
pub fn decode_tagged_pcm_frame(
    header: [u8; 5],
    payload: &[u8],
    start_ms: i64,
) -> Option<AudioFrame> {
    let speaker = match header[0] {
        0 => Speaker::SelfUser,
        1 => Speaker::RemoteParticipants,
        _ => return None,
    };
    let declared_len = u32::from_le_bytes([header[1], header[2], header[3], header[4]]) as usize;
    if declared_len == 0
        || declared_len > MAX_TAGGED_FRAME_BYTES
        || declared_len % 2 != 0
        || payload.len() != declared_len
    {
        return None;
    }

    let samples: Vec<f32> = payload
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| f32::from(i16::from_le_bytes(*pair)) / f32::from(i16::MAX))
        .collect();

    Some(AudioFrame {
        speaker,
        sample_rate_hz: 16_000,
        start_ms,
        samples,
    })
}

/// Dual-channel macOS 14.2+ audio capture adapter backed by the `khairn-audio-tap`
/// Swift sidecar (`AVAudioEngine` + CoreAudio `CATapDescription`).
#[derive(Debug)]
pub struct MacOsAudioAdapter {
    #[cfg(target_os = "macos")]
    rx: Receiver<AudioFrame>,
    #[cfg(target_os = "macos")]
    child: Option<Child>,
    #[cfg(target_os = "macos")]
    last_mic_rms: f32,
    #[cfg(target_os = "macos")]
    last_system_rms: f32,
}

impl MacOsAudioAdapter {
    #[cfg(target_os = "macos")]
    pub fn start(mode: CaptureMode) -> Result<Self, AudioError> {
        Self::start_with_options(mode, true)
    }

    #[cfg(target_os = "macos")]
    pub fn start_with_options(
        mode: CaptureMode,
        follow_device_switches: bool,
    ) -> Result<Self, AudioError> {
        let mode_arg = match mode {
            CaptureMode::Dual => "dual",
            CaptureMode::MicOnly => "mic-only",
            CaptureMode::Replay => {
                return Err(AudioError::InvalidFixture(
                    "use WavReplayAudioAdapter for replay mode".to_owned(),
                ));
            }
        };

        let bin = find_audio_tap_binary().ok_or_else(|| {
            AudioError::DeviceUnavailable(
                "khairn-audio-tap helper not found; run ./scripts/build-macos-audio-tap.sh"
                    .to_owned(),
            )
        })?;

        let mut cmd = Command::new(bin);
        cmd.args(["--mode", mode_arg]);
        if follow_device_switches {
            cmd.arg("--follow-device-switches");
        }
        let mut child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| {
                AudioError::DeviceUnavailable(format!("spawn khairn-audio-tap failed: {err}"))
            })?;

        let Some(mut stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(AudioError::DeviceUnavailable(
                "khairn-audio-tap stdout unavailable".to_owned(),
            ));
        };

        let (tx, rx) = mpsc::sync_channel::<AudioFrame>(256);
        let started = Instant::now();

        thread::spawn(move || {
            let mut header = [0u8; 5];
            let mut payload = Vec::new();
            loop {
                if stdout.read_exact(&mut header).is_err() {
                    break;
                }
                let byte_len =
                    u32::from_le_bytes([header[1], header[2], header[3], header[4]]) as usize;
                if byte_len == 0 || byte_len > MAX_TAGGED_FRAME_BYTES || byte_len % 2 != 0 {
                    break;
                }
                payload.resize(byte_len, 0);
                if stdout.read_exact(&mut payload).is_err() {
                    break;
                }
                let start_ms = i64::try_from(started.elapsed().as_millis()).unwrap_or(0);
                if let Some(frame) = decode_tagged_pcm_frame(header, &payload, start_ms) {
                    if tx.try_send(frame).is_err() {
                        // Bounded channel backpressure: drop newest chunk rather than blocking.
                        continue;
                    }
                }
            }
        });

        Ok(Self {
            rx,
            child: Some(child),
            last_mic_rms: 0.0,
            last_system_rms: 0.0,
        })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn start(_mode: CaptureMode) -> Result<Self, AudioError> {
        Self::start_with_options(_mode, true)
    }

    #[cfg(not(target_os = "macos"))]
    pub fn start_with_options(
        _mode: CaptureMode,
        _follow_device_switches: bool,
    ) -> Result<Self, AudioError> {
        Err(AudioError::DeviceUnavailable(
            "CoreAudio Process Tap capture requires macOS 14.2 or later".to_owned(),
        ))
    }

    pub fn stop(&mut self) {
        #[cfg(target_os = "macos")]
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for MacOsAudioAdapter {
    fn drop(&mut self) {
        self.stop();
    }
}

impl AudioCapturePort for MacOsAudioAdapter {
    fn next_frame(&mut self) -> Result<Option<AudioFrame>, AudioError> {
        #[cfg(target_os = "macos")]
        {
            match self.rx.try_recv() {
                Ok(frame) => {
                    let rms = compute_rms(&frame.samples);
                    match frame.speaker {
                        Speaker::SelfUser => self.last_mic_rms = rms,
                        Speaker::RemoteParticipants => self.last_system_rms = rms,
                    }
                    Ok(Some(frame))
                }
                Err(mpsc::TryRecvError::Empty) | Err(mpsc::TryRecvError::Disconnected) => Ok(None),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            Ok(None)
        }
    }

    fn levels(&self) -> AudioLevels {
        #[cfg(target_os = "macos")]
        {
            AudioLevels {
                mic_rms: self.last_mic_rms,
                system_rms: self.last_system_rms,
                echo_risk: detect_echo_risk(self.last_mic_rms, self.last_system_rms),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            AudioLevels {
                mic_rms: 0.0,
                system_rms: 0.0,
                echo_risk: false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_valid_tagged_frames_when_decoded_then_preserves_speaker_and_samples() {
        let mut payload = Vec::new();
        payload.extend_from_slice(&0i16.to_le_bytes());
        payload.extend_from_slice(&i16::MAX.to_le_bytes());
        let len_le = (payload.len() as u32).to_le_bytes();

        let mic_frame = decode_tagged_pcm_frame(
            [0, len_le[0], len_le[1], len_le[2], len_le[3]],
            &payload,
            42,
        );
        assert!(matches!(
            mic_frame,
            Some(ref f) if f.speaker == Speaker::SelfUser && f.start_ms == 42 && f.samples.len() == 2 && (f.samples[1] - 1.0).abs() < 1e-4
        ));

        let sys_frame = decode_tagged_pcm_frame(
            [1, len_le[0], len_le[1], len_le[2], len_le[3]],
            &payload,
            99,
        );
        assert!(matches!(
            sys_frame,
            Some(ref f) if f.speaker == Speaker::RemoteParticipants && f.start_ms == 99
        ));
    }

    #[test]
    fn given_invalid_or_oversized_tagged_frame_when_decoded_then_returns_none() {
        assert_eq!(decode_tagged_pcm_frame([2, 2, 0, 0, 0], &[0, 0], 0), None);
        assert_eq!(
            decode_tagged_pcm_frame([0, 3, 0, 0, 0], &[0, 0, 0], 0),
            None
        );
        let huge = (MAX_TAGGED_FRAME_BYTES as u32 + 2).to_le_bytes();
        assert_eq!(
            decode_tagged_pcm_frame([0, huge[0], huge[1], huge[2], huge[3]], &[], 0),
            None
        );
    }
}
