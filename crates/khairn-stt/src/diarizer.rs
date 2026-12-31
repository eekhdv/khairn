use std::path::{Path, PathBuf};

use khairn_domain::SttError;
use tract_onnx::prelude::*;

use crate::fbank::{extract_kaldi_fbank_80, FBANK_NUM_BINS};

pub const SPEAKER_MODEL_FILENAME: &str = "wespeaker_en_voxceleb_resnet34_LM.onnx";
pub const MIN_VALID_SPEAKER_MODEL_BYTES: u64 = 15_000_000;
pub const DIARIZER_WINDOW_FRAMES: usize = 200; // 2.0 s @ 10 ms hop
pub const DIARIZER_WINDOW_STRIDE: usize = 100; // 50% overlap

const MAX_CENTROID_WEIGHT: usize = 12;

fn reflected_frame_index(r: usize, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    let period = 2 * (len - 1);
    let m = r % period;
    if m < len {
        m
    } else {
        period - m
    }
}

/// Discovers the local WeSpeaker ONNX speaker-embedding model if present and valid.
pub fn discover_speaker_model(models_dir: &Path) -> Option<PathBuf> {
    let candidate = models_dir.join(SPEAKER_MODEL_FILENAME);
    let meta = std::fs::metadata(&candidate).ok()?;
    if meta.is_file() && meta.len() >= MIN_VALID_SPEAKER_MODEL_BYTES {
        Some(candidate)
    } else {
        None
    }
}

pub trait SpeakerEmbeddingExtractor: Send + Sync {
    fn extract(&self, pcm_16k: &[f32]) -> Result<Vec<f32>, SttError>;
}

fn l2_normalize(vec: &mut [f32]) {
    let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 1e-8 && norm.is_finite() {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom <= 1e-8 || !denom.is_finite() {
        0.0
    } else {
        dot / denom
    }
}

type TractSpeakerPlan = std::sync::Arc<TypedRunnableModel>;

/// Pure-Rust `tract-onnx` speaker embedding extractor using fixed `[1, 200, 80]` windows.
pub struct TractSpeakerEmbeddingExtractor {
    plan: TractSpeakerPlan,
}

impl TractSpeakerEmbeddingExtractor {
    pub fn load(model_path: &Path) -> Result<Self, SttError> {
        let model = tract_onnx::onnx()
            .model_for_path(model_path)
            .map_err(|err| SttError::Failed(format!("load speaker onnx model: {err}")))?
            .with_input_fact(
                0,
                InferenceFact::dt_shape(
                    f32::datum_type(),
                    tvec!(1usize, DIARIZER_WINDOW_FRAMES, FBANK_NUM_BINS),
                ),
            )
            .map_err(|err| SttError::Failed(format!("set speaker onnx input shape: {err}")))?
            .into_optimized()
            .map_err(|err| SttError::Failed(format!("optimize speaker onnx model: {err}")))?
            .into_runnable()
            .map_err(|err| SttError::Failed(format!("build speaker onnx plan: {err}")))?;
        Ok(Self { plan: model })
    }

    fn run_window(&self, window: &[[f32; FBANK_NUM_BINS]]) -> Result<Vec<f32>, SttError> {
        let mut flat = vec![0.0f32; DIARIZER_WINDOW_FRAMES * FBANK_NUM_BINS];
        for r in 0..DIARIZER_WINDOW_FRAMES {
            let src = &window[reflected_frame_index(r, window.len())];
            let dst_start = r * FBANK_NUM_BINS;
            flat[dst_start..dst_start + FBANK_NUM_BINS].copy_from_slice(src);
        }
        let tensor = Tensor::from_shape(&[1, DIARIZER_WINDOW_FRAMES, FBANK_NUM_BINS], &flat)
            .map_err(|err| SttError::Failed(format!("build speaker input tensor: {err}")))?;
        let outputs = self
            .plan
            .run(tvec!(tensor.into()))
            .map_err(|err| SttError::Failed(format!("run speaker onnx inference: {err}")))?;
        let first = outputs
            .first()
            .ok_or_else(|| SttError::Failed("speaker onnx returned no outputs".to_owned()))?;
        let slice = first
            .to_plain_array_view::<f32>()
            .map_err(|err| SttError::Failed(format!("read speaker embedding output: {err}")))?;
        let mut emb: Vec<f32> = slice.iter().copied().collect();
        if emb.is_empty() || emb.iter().any(|v| !v.is_finite()) {
            return Err(SttError::Failed(
                "speaker embedding output was empty or non-finite".to_owned(),
            ));
        }
        l2_normalize(&mut emb);
        Ok(emb)
    }
}

impl SpeakerEmbeddingExtractor for TractSpeakerEmbeddingExtractor {
    fn extract(&self, pcm_16k: &[f32]) -> Result<Vec<f32>, SttError> {
        let frames = extract_kaldi_fbank_80(pcm_16k);
        if frames.is_empty() {
            return Err(SttError::Failed(
                "audio slice too short for speaker embedding".to_owned(),
            ));
        }
        if frames.len() <= DIARIZER_WINDOW_FRAMES {
            return self.run_window(&frames);
        }

        let mut acc: Vec<f32> = Vec::new();
        let mut count = 0usize;
        let mut offset = 0usize;
        while offset < frames.len() {
            let end = (offset + DIARIZER_WINDOW_FRAMES).min(frames.len());
            let emb = self.run_window(&frames[offset..end])?;
            if acc.is_empty() {
                acc = vec![0.0f32; emb.len()];
            }
            for (a, v) in acc.iter_mut().zip(emb.iter()) {
                *a += *v;
            }
            count += 1;
            if end == frames.len() {
                break;
            }
            offset += DIARIZER_WINDOW_STRIDE;
        }
        if count > 0 {
            let inv = 1.0 / (count as f32);
            for a in &mut acc {
                *a *= inv;
            }
        }
        l2_normalize(&mut acc);
        Ok(acc)
    }
}

/// Deterministic pure-Rust acoustic embedding extractor for offline tests without ONNX weights.
#[derive(Debug, Default, Clone, Copy)]
pub struct MockSpeakerEmbeddingExtractor;

impl SpeakerEmbeddingExtractor for MockSpeakerEmbeddingExtractor {
    fn extract(&self, pcm_16k: &[f32]) -> Result<Vec<f32>, SttError> {
        if pcm_16k.is_empty() {
            return Err(SttError::Failed("empty audio slice".to_owned()));
        }
        let mut zcr = 0.0f32;
        for pair in pcm_16k.windows(2) {
            if (pair[0] >= 0.0) != (pair[1] >= 0.0) {
                zcr += 1.0;
            }
        }
        let zcr_norm = (zcr / (pcm_16k.len() as f32)).clamp(0.0, 1.0);
        // 8-bin pseudo-spectrum from zero-crossing rate bands.
        let mut emb = vec![0.0f32; 8];
        for (i, slot) in emb.iter_mut().enumerate() {
            let center = (i as f32 + 0.5) / 8.0;
            let dist = (zcr_norm - center).abs();
            *slot = (-dist * dist * 40.0).exp();
        }
        l2_normalize(&mut emb);
        Ok(emb)
    }
}

#[derive(Debug, Clone)]
struct SpeakerCluster {
    id: String,
    label: String,
    centroid: Vec<f32>,
    count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignedSpeaker {
    pub speaker_id: String,
    pub label: String,
}

/// Online cosine-centroid clusterer for remote channel (`RemoteParticipants`) utterances.
pub struct OnlineSpeakerClusterer {
    similarity_threshold: f32,
    max_speakers: usize,
    min_voiced_samples: usize,
    short_turn_inherit_ms: i64,
    clusters: Vec<SpeakerCluster>,
    last_speaker: Option<(AssignedSpeaker, i64)>,
}

impl Default for OnlineSpeakerClusterer {
    fn default() -> Self {
        Self::new(0.58, 8, 9_600, 6_000)
    }
}

impl OnlineSpeakerClusterer {
    pub fn new(
        similarity_threshold: f32,
        max_speakers: usize,
        min_voiced_samples: usize,
        short_turn_inherit_ms: i64,
    ) -> Self {
        Self {
            similarity_threshold,
            max_speakers: max_speakers.max(1),
            min_voiced_samples,
            short_turn_inherit_ms,
            clusters: Vec::new(),
            last_speaker: None,
        }
    }

    pub fn reset_turn_context(&mut self) {
        self.last_speaker = None;
    }

    pub fn assign_utterance(
        &mut self,
        pcm_16k: &[f32],
        start_ms: i64,
        end_ms: i64,
        extractor: &dyn SpeakerEmbeddingExtractor,
    ) -> Option<AssignedSpeaker> {
        if pcm_16k.len() < self.min_voiced_samples {
            if let Some((prev, prev_end_ms)) = self.last_speaker.clone() {
                if start_ms.saturating_sub(prev_end_ms) <= self.short_turn_inherit_ms {
                    self.last_speaker = Some((prev.clone(), end_ms));
                    return Some(prev);
                }
            }
            if pcm_16k.len() < 3_200 {
                return self.last_speaker.as_ref().map(|(s, _)| s.clone());
            }
        }

        let emb = extractor.extract(pcm_16k).ok()?;
        let mut best_idx: Option<usize> = None;
        let mut best_sim = f32::NEG_INFINITY;
        for (idx, cluster) in self.clusters.iter().enumerate() {
            let sim = cosine_similarity(&cluster.centroid, &emb);
            if sim > best_sim {
                best_sim = sim;
                best_idx = Some(idx);
            }
        }

        let assigned = match best_idx {
            Some(idx)
                if best_sim >= self.similarity_threshold
                    || self.clusters.len() >= self.max_speakers =>
            {
                let cluster = &mut self.clusters[idx];
                if best_sim >= self.similarity_threshold {
                    let prev_w = cluster.count.min(MAX_CENTROID_WEIGHT) as f32;
                    let total_w = prev_w + 1.0;
                    for (c, v) in cluster.centroid.iter_mut().zip(emb.iter()) {
                        *c = (*c * prev_w + *v) / total_w;
                    }
                    l2_normalize(&mut cluster.centroid);
                    cluster.count += 1;
                }
                AssignedSpeaker {
                    speaker_id: cluster.id.clone(),
                    label: cluster.label.clone(),
                }
            }
            _ => {
                let num = self.clusters.len() + 1;
                let id = format!("remote_{num}");
                let label = format!("Speaker {num}");
                self.clusters.push(SpeakerCluster {
                    id: id.clone(),
                    label: label.clone(),
                    centroid: emb,
                    count: 1,
                });
                AssignedSpeaker {
                    speaker_id: id,
                    label,
                }
            }
        };

        self.last_speaker = Some((assigned.clone(), end_ms));
        Some(assigned)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;

    fn tone(freq_hz: f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|i| (2.0 * PI * freq_hz * i as f32 / 16_000.0).sin() * 0.5)
            .collect()
    }

    #[test]
    fn given_two_distinct_speakers_when_clustered_then_assigns_speaker_1_and_speaker_2() {
        let extractor = MockSpeakerEmbeddingExtractor;
        let mut clusterer = OnlineSpeakerClusterer::default();

        let spk_a1 = tone(180.0, 16_000);
        let spk_b1 = tone(1_800.0, 16_000);
        let spk_a2 = tone(190.0, 16_000);

        let a1 = clusterer.assign_utterance(&spk_a1, 0, 1_000, &extractor);
        let b1 = clusterer.assign_utterance(&spk_b1, 1_200, 2_200, &extractor);
        let a2 = clusterer.assign_utterance(&spk_a2, 2_400, 3_400, &extractor);

        assert_eq!(
            a1,
            Some(AssignedSpeaker {
                speaker_id: "remote_1".to_owned(),
                label: "Speaker 1".to_owned(),
            })
        );
        assert_eq!(
            b1,
            Some(AssignedSpeaker {
                speaker_id: "remote_2".to_owned(),
                label: "Speaker 2".to_owned(),
            })
        );
        assert_eq!(a2, a1);
    }

    #[test]
    fn given_short_backchannel_within_window_then_inherits_previous_speaker() {
        let extractor = MockSpeakerEmbeddingExtractor;
        let mut clusterer = OnlineSpeakerClusterer::default();

        let spk_a = tone(200.0, 16_000);
        let first = clusterer.assign_utterance(&spk_a, 0, 1_000, &extractor);
        let short_backchannel = tone(1_600.0, 4_000); // 0.25s < 0.6s min_voiced_samples
        let inherited = clusterer.assign_utterance(&short_backchannel, 2_000, 2_250, &extractor);

        assert_eq!(inherited, first);
    }

    #[test]
    fn given_max_speaker_cap_when_exceeded_then_reuses_closest_cluster() {
        let extractor = MockSpeakerEmbeddingExtractor;
        let mut clusterer = OnlineSpeakerClusterer::new(0.99, 2, 1_600, 0);

        let s1 = clusterer.assign_utterance(&tone(180.0, 8_000), 0, 500, &extractor);
        let s2 = clusterer.assign_utterance(&tone(1_200.0, 8_000), 600, 1_100, &extractor);
        let s3 = clusterer.assign_utterance(&tone(3_800.0, 8_000), 1_200, 1_700, &extractor);

        assert_eq!(s1.as_ref().map(|s| s.label.as_str()), Some("Speaker 1"));
        assert_eq!(s2.as_ref().map(|s| s.label.as_str()), Some("Speaker 2"));
        assert!(matches!(
            s3.as_ref().map(|s| s.speaker_id.as_str()),
            Some("remote_1" | "remote_2")
        ));
    }

    #[test]
    fn given_short_window_when_reflected_then_ping_pongs_without_wrap_jump() {
        let seq: Vec<usize> = (0..10).map(|r| reflected_frame_index(r, 4)).collect();
        assert_eq!(seq, vec![0, 1, 2, 3, 2, 1, 0, 1, 2, 3]);
        assert_eq!(reflected_frame_index(5, 1), 0);
        assert_eq!(reflected_frame_index(0, 0), 0);
    }

    #[test]
    fn given_max_speaker_cap_when_outlier_assigned_then_centroid_does_not_drift() {
        let extractor = MockSpeakerEmbeddingExtractor;
        let mut clusterer = OnlineSpeakerClusterer::new(0.95, 2, 1_600, 0);

        let spk1 = tone(180.0, 8_000);
        let spk2 = tone(1_200.0, 8_000);
        let outlier = tone(6_000.0, 8_000);

        assert!(clusterer
            .assign_utterance(&spk1, 0, 500, &extractor)
            .is_some());
        assert!(clusterer
            .assign_utterance(&spk2, 600, 1_100, &extractor)
            .is_some());
        let before: Vec<Vec<f32>> = clusterer
            .clusters
            .iter()
            .map(|c| c.centroid.clone())
            .collect();
        let before_counts: Vec<usize> = clusterer.clusters.iter().map(|c| c.count).collect();

        let _ = clusterer.assign_utterance(&outlier, 1_200, 1_700, &extractor);
        let after: Vec<Vec<f32>> = clusterer
            .clusters
            .iter()
            .map(|c| c.centroid.clone())
            .collect();
        let after_counts: Vec<usize> = clusterer.clusters.iter().map(|c| c.count).collect();
        assert_eq!(after, before);
        assert_eq!(after_counts, before_counts);
    }

    #[test]
    fn given_pause_reset_when_short_turn_arrives_then_does_not_inherit_pre_pause_speaker() {
        let extractor = MockSpeakerEmbeddingExtractor;
        let mut clusterer = OnlineSpeakerClusterer::default();

        let spk_a = tone(200.0, 16_000);
        let first = clusterer.assign_utterance(&spk_a, 0, 1_000, &extractor);
        assert!(first.is_some());

        clusterer.reset_turn_context();

        let short_after_pause = tone(1_800.0, 4_000);
        let after = clusterer.assign_utterance(&short_after_pause, 2_000, 2_250, &extractor);
        assert_ne!(after, first);
    }

    #[test]
    #[ignore = "requires local wespeaker_en_voxceleb_resnet34_LM.onnx via KHAIRN_TEST_SPEAKER_MODEL"]
    fn real_wespeaker_onnx_extracts_unit_embeddings_and_reports_latency() {
        use std::io::Write;
        use std::time::Instant;

        let Ok(model_path_str) = std::env::var("KHAIRN_TEST_SPEAKER_MODEL") else {
            panic!("set KHAIRN_TEST_SPEAKER_MODEL to run real WeSpeaker smoke test");
        };
        let model_path = Path::new(&model_path_str);
        let t_load = Instant::now();
        let Ok(extractor) = TractSpeakerEmbeddingExtractor::load(model_path) else {
            panic!("failed loading real WeSpeaker ONNX model");
        };
        let load_ms = t_load.elapsed().as_millis();

        let speech_like = |freq: f32, samples: usize| -> Vec<f32> {
            (0..samples)
                .map(|i| {
                    let t = i as f32 / 16_000.0;
                    let env = 0.5 + 0.5 * (2.0 * PI * 4.0 * t).sin();
                    ((2.0 * PI * freq * t).sin() + 0.4 * (2.0 * PI * freq * 2.1 * t).sin())
                        * 0.25
                        * env
                })
                .collect()
        };

        let pcm_2s = speech_like(160.0, 32_000);
        let pcm_08s = speech_like(160.0, 12_800);

        let t_2s = Instant::now();
        let Ok(emb_2s) = extractor.extract(&pcm_2s) else {
            panic!("failed extracting 2.0s embedding");
        };
        let ms_2s = t_2s.elapsed().as_millis();

        let t_08s = Instant::now();
        let Ok(emb_08s) = extractor.extract(&pcm_08s) else {
            panic!("failed extracting 0.8s reflected embedding");
        };
        let ms_08s = t_08s.elapsed().as_millis();

        let Ok(emb_2s_repeat) = extractor.extract(&pcm_2s) else {
            panic!("failed extracting repeat 2.0s embedding");
        };

        let norm_2s = emb_2s.iter().map(|v| v * v).sum::<f32>().sqrt();
        let norm_08s = emb_08s.iter().map(|v| v * v).sum::<f32>().sqrt();
        let same_cos = cosine_similarity(&emb_2s, &emb_2s_repeat);
        let reflect_cos = cosine_similarity(&emb_2s, &emb_08s);

        let _ = writeln!(
            std::io::stderr(),
            "WeSpeaker ONNX smoke: dim={} load_ms={} extract_2s_ms={} extract_08s_ms={} norm_2s={:.4} norm_08s={:.4} same_cos={:.4} reflect_cos={:.4}",
            emb_2s.len(),
            load_ms,
            ms_2s,
            ms_08s,
            norm_2s,
            norm_08s,
            same_cos,
            reflect_cos
        );

        assert!(!emb_2s.is_empty());
        assert_eq!(emb_2s.len(), emb_08s.len());
        assert!(emb_2s.iter().all(|v| v.is_finite()));
        assert!(emb_08s.iter().all(|v| v.is_finite()));
        assert!((norm_2s - 1.0).abs() < 1e-3);
        assert!((norm_08s - 1.0).abs() < 1e-3);
        assert!(same_cos > 0.99);
    }
}
