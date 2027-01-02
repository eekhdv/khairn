use std::f32::consts::PI;

pub const FBANK_SAMPLE_RATE_HZ: f32 = 16_000.0;
pub const FBANK_FRAME_LEN: usize = 400; // 25 ms @ 16 kHz
pub const FBANK_FRAME_HOP: usize = 160; // 10 ms @ 16 kHz
pub const FBANK_FFT_SIZE: usize = 512;
pub const FBANK_NUM_BINS: usize = 80;
const PRE_EMPHASIS: f32 = 0.97;
const LOW_FREQ_HZ: f32 = 20.0;
const HIGH_FREQ_HZ: f32 = 7_600.0;
const LOG_FLOOR: f32 = 1e-10;

fn hz_to_mel(hz: f32) -> f32 {
    1_127.0 * (1.0 + hz / 700.0).ln()
}

fn povey_window(len: usize) -> Vec<f32> {
    if len <= 1 {
        return vec![1.0; len];
    }
    let denom = (len - 1) as f32;
    (0..len)
        .map(|i| {
            let phase = (2.0 * PI * i as f32) / denom;
            (0.5 - 0.5 * phase.cos()).max(0.0).powf(0.85)
        })
        .collect()
}

fn build_mel_filterbank() -> Vec<Vec<f32>> {
    let n_freqs = FBANK_FFT_SIZE / 2 + 1;
    let mel_low = hz_to_mel(LOW_FREQ_HZ);
    let mel_high = hz_to_mel(HIGH_FREQ_HZ);
    let mel_delta = (mel_high - mel_low) / (FBANK_NUM_BINS + 1) as f32;
    let fft_bin_width = FBANK_SAMPLE_RATE_HZ / FBANK_FFT_SIZE as f32;

    let mut filters = Vec::with_capacity(FBANK_NUM_BINS);
    for b in 0..FBANK_NUM_BINS {
        let left_mel = mel_low + (b as f32) * mel_delta;
        let center_mel = mel_low + ((b + 1) as f32) * mel_delta;
        let right_mel = mel_low + ((b + 2) as f32) * mel_delta;
        let mut weights = vec![0.0f32; n_freqs];
        for (k, w) in weights.iter_mut().enumerate() {
            let mel = hz_to_mel((k as f32) * fft_bin_width);
            if mel > left_mel && mel < center_mel {
                *w = (mel - left_mel) / (center_mel - left_mel);
            } else if mel >= center_mel && mel < right_mel {
                *w = (right_mel - mel) / (right_mel - center_mel);
            }
        }
        filters.push(weights);
    }
    filters
}

/// In-place iterative radix-2 Cooley-Tukey FFT (`re.len() == im.len()`, power of 2).
fn fft_in_place(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);

    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let half = len / 2;
        let angle_step = -2.0 * PI / (len as f32);
        let w_step_re = angle_step.cos();
        let w_step_im = angle_step.sin();

        let mut start = 0usize;
        while start < n {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let u_idx = start + k;
                let v_idx = u_idx + half;
                let t_re = w_re * re[v_idx] - w_im * im[v_idx];
                let t_im = w_re * im[v_idx] + w_im * re[v_idx];
                re[v_idx] = re[u_idx] - t_re;
                im[v_idx] = im[u_idx] - t_im;
                re[u_idx] += t_re;
                im[u_idx] += t_im;

                let next_w_re = w_re * w_step_re - w_im * w_step_im;
                w_im = w_re * w_step_im + w_im * w_step_re;
                w_re = next_w_re;
            }
            start += len;
        }
        len <<= 1;
    }
}

/// Extracts Kaldi-compatible 80-bin log-Mel filterbanks from 16 kHz mono PCM samples
/// with per-utterance cepstral mean normalization (CMVN).
pub fn extract_kaldi_fbank_80(pcm_16k: &[f32]) -> Vec<[f32; FBANK_NUM_BINS]> {
    if pcm_16k.len() < FBANK_FRAME_LEN {
        return Vec::new();
    }
    let window = povey_window(FBANK_FRAME_LEN);
    let filters = build_mel_filterbank();
    let n_freqs = FBANK_FFT_SIZE / 2 + 1;
    let num_frames = (pcm_16k.len() - FBANK_FRAME_LEN) / FBANK_FRAME_HOP + 1;

    let mut frames = Vec::with_capacity(num_frames);
    let mut re = vec![0.0f32; FBANK_FFT_SIZE];
    let mut im = vec![0.0f32; FBANK_FFT_SIZE];
    let mut power = vec![0.0f32; n_freqs];

    for frame_idx in 0..num_frames {
        let start = frame_idx * FBANK_FRAME_HOP;
        let slice = &pcm_16k[start..start + FBANK_FRAME_LEN];
        let mean: f32 = slice.iter().sum::<f32>() / (FBANK_FRAME_LEN as f32);

        re.fill(0.0);
        im.fill(0.0);
        let mut prev = slice[0] - mean;
        for i in 0..FBANK_FRAME_LEN {
            let cur = slice[i] - mean;
            let pre = if i == 0 {
                cur - PRE_EMPHASIS * cur
            } else {
                cur - PRE_EMPHASIS * prev
            };
            prev = cur;
            re[i] = pre * window[i];
        }

        fft_in_place(&mut re, &mut im);
        for (k, p) in power.iter_mut().enumerate() {
            *p = re[k] * re[k] + im[k] * im[k];
        }

        let mut mel_frame = [0.0f32; FBANK_NUM_BINS];
        for (b, weights) in filters.iter().enumerate() {
            let mut energy = 0.0f32;
            for (k, &w) in weights.iter().enumerate() {
                if w > 0.0 {
                    energy += w * power[k];
                }
            }
            mel_frame[b] = energy.max(LOG_FLOOR).ln();
        }
        frames.push(mel_frame);
    }

    // Per-utterance mean subtraction (CMVN) matching WeSpeaker ResNet34 LM inference.
    if !frames.is_empty() {
        let inv = 1.0 / (frames.len() as f32);
        let mut means = [0.0f32; FBANK_NUM_BINS];
        for frame in &frames {
            for b in 0..FBANK_NUM_BINS {
                means[b] += frame[b];
            }
        }
        for m in &mut means {
            *m *= inv;
        }
        for frame in &mut frames {
            for b in 0..FBANK_NUM_BINS {
                frame[b] -= means[b];
            }
        }
    }

    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine_wave(freq_hz: f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|i| (2.0 * PI * freq_hz * i as f32 / FBANK_SAMPLE_RATE_HZ).sin() * 0.4)
            .collect()
    }

    #[test]
    fn given_one_second_audio_when_extracted_then_returns_98_finite_80_bin_frames() {
        let pcm = sine_wave(220.0, 16_000);
        let fb = extract_kaldi_fbank_80(&pcm);
        assert_eq!(fb.len(), 98);
        assert!(fb.iter().all(|frame| frame.iter().all(|v| v.is_finite())));
    }

    #[test]
    fn given_silence_and_short_audio_when_extracted_then_handles_without_nans() {
        assert!(extract_kaldi_fbank_80(&vec![0.0; 100]).is_empty());
        let silence = extract_kaldi_fbank_80(&vec![0.0; 3_200]);
        assert!(!silence.is_empty());
        assert!(silence
            .iter()
            .all(|frame| frame.iter().all(|v| v.is_finite())));
    }

    #[test]
    fn given_two_different_pitches_when_compared_then_produce_distinct_peak_bins() {
        let low = extract_kaldi_fbank_80(&sine_wave(180.0, 8_000));
        let high = extract_kaldi_fbank_80(&sine_wave(650.0, 8_000));
        let sum_diff: f32 = low
            .iter()
            .zip(high.iter())
            .flat_map(|(a, b)| a.iter().zip(b.iter()).map(|(x, y)| (x - y).abs()))
            .sum();
        assert!(sum_diff > 1.0);
    }

    #[test]
    fn given_speech_like_signal_when_cmvn_applied_then_each_bin_has_near_zero_mean() {
        let mut pcm = sine_wave(240.0, 24_000);
        for (i, sample) in pcm.iter_mut().enumerate() {
            let mod_env = 0.5 + 0.5 * (2.0 * PI * 3.0 * i as f32 / FBANK_SAMPLE_RATE_HZ).sin();
            *sample *= mod_env;
        }
        let fb = extract_kaldi_fbank_80(&pcm);
        assert!(!fb.is_empty());
        for b in 0..FBANK_NUM_BINS {
            let mean: f32 = fb.iter().map(|f| f[b]).sum::<f32>() / (fb.len() as f32);
            assert!(mean.abs() < 1e-4, "bin {b} CMVN mean too large: {mean}");
        }
    }
}
