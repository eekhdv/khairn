use std::collections::VecDeque;

use khairn_domain::{AudioFrame, Speaker};
use khairn_stt::VadGate;

pub const PRE_ROLL_SAMPLES: usize = 4_800; // 300ms @ 16 kHz
pub const LIVE_MIN_FLUSH_SAMPLES: usize = 4_000; // 250ms @ 16 kHz
pub const LIVE_SOFT_SPLIT_SAMPLES: usize = 128_000; // 8s @ 16 kHz (split at quiet dip)
pub const LIVE_MAX_BUFFER_SAMPLES: usize = 224_000; // 14s @ 16 kHz hard cap
pub const LIVE_OVERLAP_SAMPLES: usize = 4_800; // 300ms overlap on hard cap split
pub const LIVE_DIP_SILENCE_MS: i64 = 180; // brief gap between words after >= 8s
pub const LIVE_SILENCE_HANGOVER_MS: i64 = 1_000; // preserve natural thinking pauses
pub const VAD_ONSET_RMS: f32 = 0.0055;
pub const VAD_RELEASE_RMS: f32 = 0.0035;

pub const MAX_REMOTE_DIARIZE_BUFFER_SAMPLES: usize = 16_000 * 30; // ~30s @ 16 kHz
pub const MAX_REMOTE_DIARIZE_SLICE_SAMPLES: usize = 48_000; // 3s @ 16 kHz

/// Buffers conversational utterances per speaker with a warm 300ms pre-roll ring buffer,
/// hysteresis VAD gating, natural 1s thinking-pause hangover, and 8s-14s energy-dip splitting
/// so sentences stay intact and word boundaries are never clipped.
pub struct SpeakerUtteranceBuffer {
    speaker: Speaker,
    sample_rate_hz: u32,
    in_speech: bool,
    start_ms: i64,
    last_speech_ms: i64,
    pre_roll: VecDeque<f32>,
    samples: Vec<f32>,
}

impl SpeakerUtteranceBuffer {
    pub fn new(speaker: Speaker) -> Self {
        Self {
            speaker,
            sample_rate_hz: 16_000,
            in_speech: false,
            start_ms: 0,
            last_speech_ms: 0,
            pre_roll: VecDeque::with_capacity(PRE_ROLL_SAMPLES),
            samples: Vec::new(),
        }
    }

    fn push_pre_roll(&mut self, incoming: &[f32]) {
        for &s in incoming {
            if self.pre_roll.len() >= PRE_ROLL_SAMPLES {
                let _ = self.pre_roll.pop_front();
            }
            self.pre_roll.push_back(s);
        }
    }

    fn seed_pre_roll_from_tail(&mut self, flushed: &[f32]) {
        self.pre_roll.clear();
        let start = flushed.len().saturating_sub(PRE_ROLL_SAMPLES);
        for &s in &flushed[start..] {
            self.pre_roll.push_back(s);
        }
    }

    pub fn take_frame(&mut self, keep_overlap: bool) -> Option<AudioFrame> {
        if self.samples.len() < LIVE_MIN_FLUSH_SAMPLES {
            let leftover = std::mem::take(&mut self.samples);
            self.seed_pre_roll_from_tail(&leftover);
            self.in_speech = false;
            return None;
        }
        let samples = std::mem::take(&mut self.samples);
        let frame_start = self.start_ms;
        if keep_overlap && samples.len() > LIVE_OVERLAP_SAMPLES {
            let tail = &samples[samples.len() - LIVE_OVERLAP_SAMPLES..];
            self.samples.extend_from_slice(tail);
            let overlap_ms =
                i64::try_from(LIVE_OVERLAP_SAMPLES as u64 * 1000 / u64::from(self.sample_rate_hz))
                    .unwrap_or(300);
            self.start_ms = self.last_speech_ms.saturating_sub(overlap_ms);
            self.in_speech = true;
        } else {
            // Keep pre-roll warm from the flushed tail so the next sentence never clips its onset.
            self.seed_pre_roll_from_tail(&samples);
            self.in_speech = false;
        }
        Some(AudioFrame {
            speaker: self.speaker,
            sample_rate_hz: self.sample_rate_hz,
            start_ms: frame_start,
            samples,
        })
    }

    pub fn ingest(&mut self, frame: &AudioFrame) -> Option<AudioFrame> {
        let rms = VadGate::rms(&frame.samples);
        let active_speech = if self.in_speech {
            rms >= VAD_RELEASE_RMS
        } else {
            rms >= VAD_ONSET_RMS
        };

        if !self.in_speech {
            if active_speech {
                self.in_speech = true;
                self.sample_rate_hz = frame.sample_rate_hz.max(1);
                let pre_ms = i64::try_from(
                    self.pre_roll.len() as u64 * 1000 / u64::from(self.sample_rate_hz),
                )
                .unwrap_or(0);
                self.start_ms = frame.start_ms.saturating_sub(pre_ms);
                self.last_speech_ms = frame.start_ms;
                self.samples.extend(self.pre_roll.drain(..));
                self.samples.extend_from_slice(&frame.samples);
            } else {
                self.push_pre_roll(&frame.samples);
            }
            return None;
        }

        // Currently in an active utterance: keep trailing hangover audio too.
        self.samples.extend_from_slice(&frame.samples);
        if active_speech {
            self.last_speech_ms = frame.start_ms;
        }

        let silence_ms = frame.start_ms.saturating_sub(self.last_speech_ms);
        if self.samples.len() >= LIVE_MAX_BUFFER_SAMPLES {
            return self.take_frame(true);
        }
        if self.samples.len() >= LIVE_SOFT_SPLIT_SAMPLES
            && !active_speech
            && silence_ms >= LIVE_DIP_SILENCE_MS
        {
            return self.take_frame(false);
        }
        if !active_speech && silence_ms >= LIVE_SILENCE_HANGOVER_MS {
            return self.take_frame(false);
        }
        None
    }
}

pub fn frame_end_ms(start_ms: i64, sample_count: usize) -> i64 {
    let dur_ms = i64::try_from((sample_count as u64) * 1_000 / 16_000).unwrap_or(0);
    start_ms.saturating_add(dur_ms)
}

pub fn slice_remote_pcm(ring: &VecDeque<(i64, Vec<f32>)>, start_ms: i64, end_ms: i64) -> Vec<f32> {
    let pad_start = start_ms.saturating_sub(250);
    let pad_end = end_ms.saturating_add(250);
    let mut pcm = Vec::new();
    for (frame_ms, samples) in ring {
        let f_end = frame_end_ms(*frame_ms, samples.len());
        if f_end >= pad_start && *frame_ms <= pad_end {
            pcm.extend_from_slice(samples);
        }
    }
    if pcm.len() > MAX_REMOTE_DIARIZE_SLICE_SAMPLES {
        let drop_len = pcm.len() - MAX_REMOTE_DIARIZE_SLICE_SAMPLES;
        pcm.drain(0..drop_len);
        return pcm;
    }
    if pcm.len() < 3_200 {
        // Fallback bounded by sample count (not frame count) and time proximity.
        let min_fallback_end = start_ms.saturating_sub(500);
        let mut tail: Vec<&[f32]> = Vec::new();
        let mut tail_samples = 0usize;
        for (frame_ms, samples) in ring.iter().rev() {
            if frame_end_ms(*frame_ms, samples.len()) < min_fallback_end {
                break;
            }
            if tail_samples >= MAX_REMOTE_DIARIZE_SLICE_SAMPLES {
                break;
            }
            let remaining = MAX_REMOTE_DIARIZE_SLICE_SAMPLES - tail_samples;
            if samples.len() > remaining {
                tail.push(&samples[samples.len() - remaining..]);
                tail_samples += remaining;
                break;
            }
            tail.push(samples.as_slice());
            tail_samples += samples.len();
        }
        if tail.is_empty() {
            // Clock skew safety valve: take at most 3s from the newest frames by sample count.
            for (_, samples) in ring.iter().rev() {
                if tail_samples >= MAX_REMOTE_DIARIZE_SLICE_SAMPLES {
                    break;
                }
                let remaining = MAX_REMOTE_DIARIZE_SLICE_SAMPLES - tail_samples;
                if samples.len() > remaining {
                    tail.push(&samples[samples.len() - remaining..]);
                    tail_samples += remaining;
                    break;
                }
                tail.push(samples.as_slice());
                tail_samples += samples.len();
            }
        }
        tail.reverse();
        pcm.clear();
        pcm.reserve(tail_samples);
        for s in tail {
            pcm.extend_from_slice(s);
        }
    }
    pcm
}

pub fn push_remote_pcm_ring(ring: &mut VecDeque<(i64, Vec<f32>)>, frame: &AudioFrame) {
    if frame.speaker != Speaker::RemoteParticipants || frame.samples.is_empty() {
        return;
    }
    ring.push_back((frame.start_ms, frame.samples.clone()));
    let mut total: usize = ring.iter().map(|(_, s)| s.len()).sum();
    while total > MAX_REMOTE_DIARIZE_BUFFER_SAMPLES {
        if let Some((_, dropped)) = ring.pop_front() {
            total = total.saturating_sub(dropped.len());
        } else {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_thirty_second_remote_ring_when_slicing_fallback_then_caps_samples_and_isolates_speaker(
    ) {
        let mut ring = VecDeque::new();
        // 30 seconds of 64ms (1024-sample) frames tagged with distinct amplitude per second.
        let mut ms = 0i64;
        for _ in 0..469 {
            let sec_tag = (ms / 1_000) as f32;
            ring.push_back((ms, vec![sec_tag; 1_024]));
            ms += 64;
        }

        let sliced = slice_remote_pcm(&ring, 29_500, 29_600);
        assert!(sliced.len() <= MAX_REMOTE_DIARIZE_SLICE_SAMPLES);
        assert!(sliced.iter().all(|&v| v >= 28.0));

        // Force fallback (zero primary matches around 20.0s, gap inside ring).
        let mut sparse = VecDeque::new();
        for i in 0..469 {
            let t = i * 64;
            if !(18_000..=22_000).contains(&t) {
                let tag = (t / 1_000) as f32;
                sparse.push_back((t, vec![tag; 1_024]));
            }
        }
        let fallback = slice_remote_pcm(&sparse, 20_000, 20_050);
        assert!(fallback.len() <= MAX_REMOTE_DIARIZE_SLICE_SAMPLES);
        assert!(
            fallback.iter().all(|&v| v >= 22.0),
            "fallback leaked pre-22s audio frames"
        );
    }
}
