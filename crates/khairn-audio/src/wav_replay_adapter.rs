use std::collections::VecDeque;

use khairn_domain::{AudioCapturePort, AudioError, AudioFrame, AudioLevels, Speaker};

use crate::ring_buffer::{compute_rms, detect_echo_risk};

/// Deterministic dual-channel replay adapter enabling macOS development, headless CLI
/// replay, and offline CI tests without PipeWire hardware (ADR-0002).
#[derive(Debug)]
pub struct WavReplayAudioAdapter {
    frames: VecDeque<AudioFrame>,
    last_mic_rms: f32,
    last_system_rms: f32,
}

impl WavReplayAudioAdapter {
    pub fn from_frames(frames: Vec<AudioFrame>) -> Self {
        Self {
            frames: frames.into_iter().collect(),
            last_mic_rms: 0.0,
            last_system_rms: 0.0,
        }
    }

    /// Generates a short deterministic dual-channel synthetic meeting fixture.
    pub fn synthetic_demo() -> Self {
        let frames = vec![
            AudioFrame {
                speaker: Speaker::SelfUser,
                sample_rate_hz: 16_000,
                start_ms: 0,
                samples: vec![0.12; 160],
            },
            AudioFrame {
                speaker: Speaker::RemoteParticipants,
                sample_rate_hz: 16_000,
                start_ms: 3_000,
                samples: vec![0.14; 160],
            },
            AudioFrame {
                speaker: Speaker::SelfUser,
                sample_rate_hz: 16_000,
                start_ms: 7_500,
                samples: vec![0.10; 160],
            },
            AudioFrame {
                speaker: Speaker::RemoteParticipants,
                sample_rate_hz: 16_000,
                start_ms: 11_000,
                samples: vec![0.16; 160],
            },
        ];
        Self::from_frames(frames)
    }

    /// Parses a minimal 16-bit PCM mono/stereo WAV payload into `AudioFrame`s.
    pub fn from_pcm16_wav_bytes(bytes: &[u8]) -> Result<Self, AudioError> {
        if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err(AudioError::InvalidFixture(
                "expected RIFF/WAVE header".to_owned(),
            ));
        }
        let channels = u16::from_le_bytes([bytes[22], bytes[23]]);
        let sample_rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
        if channels == 0 || sample_rate == 0 {
            return Err(AudioError::InvalidFixture(
                "invalid WAV channels or sample rate".to_owned(),
            ));
        }

        if channels == 2 {
            let mut frames = Vec::new();
            let mut sample_idx = 0u64;
            // Split stereo PCM into independent non-silent SelfUser (L) and RemoteParticipants (R)
            // runs so simultaneous dual-channel recordings preserve both speakers.
            let mut current_self = Vec::new();
            let mut current_self_start_ms = 0i64;
            let mut current_remote = Vec::new();
            let mut current_remote_start_ms = 0i64;
            for pair in bytes[44..].as_chunks::<4>().0 {
                let left = f32::from(i16::from_le_bytes([pair[0], pair[1]])) / f32::from(i16::MAX);
                let right = f32::from(i16::from_le_bytes([pair[2], pair[3]])) / f32::from(i16::MAX);
                let now_ms = i64::try_from(sample_idx * 1000 / u64::from(sample_rate)).unwrap_or(0);
                if left.abs() > 0.0 {
                    if current_self.is_empty() {
                        current_self_start_ms = now_ms;
                    }
                    current_self.push(left);
                } else if !current_self.is_empty() {
                    frames.push(AudioFrame {
                        speaker: Speaker::SelfUser,
                        sample_rate_hz: sample_rate,
                        start_ms: current_self_start_ms,
                        samples: std::mem::take(&mut current_self),
                    });
                }
                if right.abs() > 0.0 {
                    if current_remote.is_empty() {
                        current_remote_start_ms = now_ms;
                    }
                    current_remote.push(right);
                } else if !current_remote.is_empty() {
                    frames.push(AudioFrame {
                        speaker: Speaker::RemoteParticipants,
                        sample_rate_hz: sample_rate,
                        start_ms: current_remote_start_ms,
                        samples: std::mem::take(&mut current_remote),
                    });
                }
                sample_idx = sample_idx.saturating_add(1);
            }
            if !current_self.is_empty() {
                frames.push(AudioFrame {
                    speaker: Speaker::SelfUser,
                    sample_rate_hz: sample_rate,
                    start_ms: current_self_start_ms,
                    samples: current_self,
                });
            }
            if !current_remote.is_empty() {
                frames.push(AudioFrame {
                    speaker: Speaker::RemoteParticipants,
                    sample_rate_hz: sample_rate,
                    start_ms: current_remote_start_ms,
                    samples: current_remote,
                });
            }
            return Ok(Self::from_frames(frames));
        }

        let mut samples = Vec::new();
        for chunk in bytes[44..].as_chunks::<2>().0 {
            let raw = i16::from_le_bytes(*chunk);
            samples.push(f32::from(raw) / f32::from(i16::MAX));
        }

        Ok(Self::from_frames(vec![AudioFrame {
            speaker: Speaker::SelfUser,
            sample_rate_hz: sample_rate,
            start_ms: 0,
            samples,
        }]))
    }
}

impl AudioCapturePort for WavReplayAudioAdapter {
    fn next_frame(&mut self) -> Result<Option<AudioFrame>, AudioError> {
        let Some(frame) = self.frames.pop_front() else {
            return Ok(None);
        };
        let rms = compute_rms(&frame.samples);
        match frame.speaker {
            Speaker::SelfUser => self.last_mic_rms = rms,
            Speaker::RemoteParticipants => self.last_system_rms = rms,
        }
        Ok(Some(frame))
    }

    fn levels(&self) -> AudioLevels {
        AudioLevels {
            mic_rms: self.last_mic_rms,
            system_rms: self.last_system_rms,
            echo_risk: detect_echo_risk(self.last_mic_rms, self.last_system_rms),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_synthetic_demo_when_drained_then_emits_alternating_speakers() {
        let mut adapter = WavReplayAudioAdapter::synthetic_demo();
        let first = adapter.next_frame();
        let second = adapter.next_frame();
        assert!(matches!(
            first,
            Ok(Some(AudioFrame {
                speaker: Speaker::SelfUser,
                ..
            }))
        ));
        assert!(matches!(
            second,
            Ok(Some(AudioFrame {
                speaker: Speaker::RemoteParticipants,
                ..
            }))
        ));
        assert!(adapter.levels().echo_risk);
    }

    #[test]
    fn given_invalid_wav_bytes_when_parsed_then_returns_invalid_fixture_error() {
        assert!(matches!(
            WavReplayAudioAdapter::from_pcm16_wav_bytes(b"not-a-wav"),
            Err(AudioError::InvalidFixture(_))
        ));
    }
}
