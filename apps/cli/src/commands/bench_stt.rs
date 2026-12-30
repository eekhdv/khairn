use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use anyhow::{bail, Context, Result};
use khairn_domain::{AudioFrame, MeetingId, Speaker, SttEngine};
use khairn_storage::KhairnPaths;
use khairn_stt::{
    compute_cer, compute_raw_wer, compute_wer, discover_parakeet_runtime, discover_tinyasr_runtime,
    normalize_for_wer, ParakeetSttEngine, TinyAsrSttEngine, WhisperCppEngine,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchClip {
    pub id: String,
    pub category: String,
    pub language: String,
    pub wav_path: String,
    pub reference_text: String,
    #[serde(default)]
    pub context_hint: Option<String>,
}

#[derive(Debug, Clone)]
struct LoadedClip {
    meta: BenchClip,
    abs_wav: PathBuf,
    sample_rate_hz: u32,
    samples: Vec<f32>,
    duration_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipResult {
    pub id: String,
    pub category: String,
    pub expected_language: String,
    pub detected_language: Option<String>,
    pub audio_ms: f64,
    pub wall_ms: f64,
    pub reference_text: String,
    pub hypothesis: String,
    pub wer: f64,
    pub raw_wer: f64,
    pub cer: f64,
    pub edits: usize,
    pub ref_words: usize,
    pub hallucinated_on_silence: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryMetrics {
    pub clips: usize,
    pub wer: Option<f64>,
    pub raw_wer: Option<f64>,
    pub cer: Option<f64>,
    pub auto_lang_accuracy: Option<f64>,
    pub silence_hallucinations: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendSummary {
    pub backend: String,
    pub load_ms: f64,
    pub total_audio_ms: f64,
    pub total_wall_ms: f64,
    pub rtf: f64,
    pub warm_rtf: Option<f64>,
    pub warm_init_ms: Option<f64>,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub peak_rss_mb: Option<f64>,
    pub categories: BTreeMap<String, CategoryMetrics>,
    pub clips: Vec<ClipResult>,
}

/// Reads a PCM16 mono or stereo WAV file by walking RIFF subchunks so metadata/padding
/// chunks like `FLLR` (emitted by macOS `say`) or `LIST` are skipped cleanly.
pub fn read_wav_pcm16_mono(path: &Path) -> Result<(u32, Vec<f32>)> {
    let bytes = std::fs::read(path).with_context(|| format!("read WAV file {}", path.display()))?;
    parse_wav_pcm16_mono_bytes(&bytes).with_context(|| format!("parse WAV file {}", path.display()))
}

pub fn parse_wav_pcm16_mono_bytes(bytes: &[u8]) -> Result<(u32, Vec<f32>)> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        bail!("expected RIFF/WAVE header");
    }

    let mut offset = 12usize;
    let mut audio_format: Option<u16> = None;
    let mut channels: Option<u16> = None;
    let mut sample_rate: Option<u32> = None;
    let mut bits_per_sample: Option<u16> = None;
    let mut data_slice: Option<&[u8]> = None;

    while offset + 8 <= bytes.len() {
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        offset += 8;
        if offset + chunk_size > bytes.len() {
            bail!("truncated RIFF chunk");
        }
        let payload = &bytes[offset..offset + chunk_size];
        if chunk_id == b"fmt " {
            if payload.len() < 16 {
                bail!("fmt chunk too short");
            }
            audio_format = Some(u16::from_le_bytes([payload[0], payload[1]]));
            channels = Some(u16::from_le_bytes([payload[2], payload[3]]));
            sample_rate = Some(u32::from_le_bytes([
                payload[4], payload[5], payload[6], payload[7],
            ]));
            bits_per_sample = Some(u16::from_le_bytes([payload[14], payload[15]]));
        } else if chunk_id == b"data" {
            data_slice = Some(payload);
        }
        offset += chunk_size;
        if chunk_size % 2 == 1 && offset < bytes.len() {
            offset += 1;
        }
    }

    let fmt = audio_format.context("missing fmt chunk")?;
    let ch = channels.context("missing channel count")?;
    let sr = sample_rate.context("missing sample rate")?;
    let bps = bits_per_sample.context("missing bits per sample")?;
    let data = data_slice.context("missing data chunk")?;

    if fmt != 1 || bps != 16 || ch == 0 || sr == 0 {
        bail!("expected PCM16 WAV (got format={fmt}, bps={bps}, channels={ch}, rate={sr})");
    }

    let frame_bytes = usize::from(ch) * 2;
    let frame_count = data.len() / frame_bytes;
    let mut mono = Vec::with_capacity(frame_count);
    for frame in data.chunks_exact(frame_bytes) {
        let mut sum = 0.0f32;
        for c in 0..usize::from(ch) {
            let s = i16::from_le_bytes([frame[c * 2], frame[c * 2 + 1]]);
            sum += f32::from(s) / f32::from(i16::MAX);
        }
        mono.push(sum / f32::from(ch));
    }

    Ok((sr, mono))
}

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn current_process_rss_mb() -> Option<f64> {
    let pid = std::process::id().to_string();
    let out = Command::new("/bin/ps")
        .args(["-o", "rss=", "-p", &pid])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let kb = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()?;
    Some(kb / 1024.0)
}

fn parse_peak_rss_mb_from_time_stderr(stderr: &str) -> Option<f64> {
    for line in stderr.lines() {
        let trimmed = line.trim();
        // macOS `/usr/bin/time -l`: "123456789  maximum resident set size" (bytes)
        if trimmed.ends_with("maximum resident set size") {
            let num = trimmed.split_whitespace().next()?.parse::<f64>().ok()?;
            return Some(num / (1024.0 * 1024.0));
        }
        // GNU `/usr/bin/time -v`: "Maximum resident set size (kbytes): 123456"
        if let Some(rest) = trimmed.strip_prefix("Maximum resident set size (kbytes):") {
            let kb = rest.trim().parse::<f64>().ok()?;
            return Some(kb / 1024.0);
        }
    }
    None
}

fn measure_subprocess_peak_rss_mb(bin: &Path, args: &[String]) -> Option<f64> {
    let time_bin = Path::new("/usr/bin/time");
    if !time_bin.is_file() {
        return None;
    }
    let flag = if cfg!(target_os = "macos") {
        "-l"
    } else {
        "-v"
    };
    let output = Command::new(time_bin)
        .arg(flag)
        .arg(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    parse_peak_rss_mb_from_time_stderr(&stderr)
}

fn find_whisper_cli() -> Option<PathBuf> {
    for candidate in [
        "/opt/homebrew/bin/whisper-cli",
        "/usr/local/bin/whisper-cli",
        "/usr/bin/whisper-cli",
        "/opt/homebrew/bin/whisper-cpp",
        "/usr/local/bin/whisper-cpp",
    ] {
        let p = PathBuf::from(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in ["whisper-cli", "whisper-cpp"] {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn build_summary(
    backend: String,
    load_ms: f64,
    warm_rtf: Option<f64>,
    warm_init_ms: Option<f64>,
    peak_rss_mb: Option<f64>,
    clips: Vec<ClipResult>,
) -> BackendSummary {
    let total_audio_ms: f64 = clips.iter().map(|c| c.audio_ms).sum();
    let total_wall_ms: f64 = clips.iter().map(|c| c.wall_ms).sum();
    let rtf = if total_audio_ms > 0.0 {
        total_wall_ms / total_audio_ms
    } else {
        0.0
    };
    let mut walls: Vec<f64> = clips.iter().map(|c| c.wall_ms).collect();
    walls.sort_by(|a, b| a.total_cmp(b));
    let p50_ms = percentile_sorted(&walls, 0.5);
    let p95_ms = percentile_sorted(&walls, 0.95);

    let mut grouped: BTreeMap<String, Vec<&ClipResult>> = BTreeMap::new();
    for clip in &clips {
        grouped.entry(clip.category.clone()).or_default().push(clip);
    }

    let mut categories = BTreeMap::new();
    for (cat, items) in grouped {
        let mut wer_edits = 0usize;
        let mut wer_ref = 0usize;
        let mut raw_edits = 0usize;
        let mut raw_ref = 0usize;
        let mut cer_edits = 0usize;
        let mut cer_ref = 0usize;
        let mut lang_total = 0usize;
        let mut lang_hits = 0usize;
        let mut silence_hallucinations = 0usize;

        for item in &items {
            if item.reference_text.trim().is_empty() {
                if item.hallucinated_on_silence {
                    silence_hallucinations += 1;
                }
            } else {
                let w = compute_wer(&item.reference_text, &item.hypothesis);
                wer_edits += w.substitutions_and_edits;
                wer_ref += w.reference_len;
                let rw = compute_raw_wer(&item.reference_text, &item.hypothesis);
                raw_edits += rw.substitutions_and_edits;
                raw_ref += rw.reference_len;
                let c = compute_cer(&item.reference_text, &item.hypothesis);
                cer_edits += c.substitutions_and_edits;
                cer_ref += c.reference_len;
            }
            if let Some(ref det) = item.detected_language {
                if item.expected_language == "en" || item.expected_language == "ru" {
                    lang_total += 1;
                    if det.eq_ignore_ascii_case(&item.expected_language) {
                        lang_hits += 1;
                    }
                }
            }
        }

        categories.insert(
            cat,
            CategoryMetrics {
                clips: items.len(),
                wer: (wer_ref > 0).then_some(wer_edits as f64 / wer_ref as f64),
                raw_wer: (raw_ref > 0).then_some(raw_edits as f64 / raw_ref as f64),
                cer: (cer_ref > 0).then_some(cer_edits as f64 / cer_ref as f64),
                auto_lang_accuracy: (lang_total > 0)
                    .then_some(lang_hits as f64 / lang_total as f64),
                silence_hallucinations,
            },
        );
    }

    BackendSummary {
        backend,
        load_ms,
        total_audio_ms,
        total_wall_ms,
        rtf,
        warm_rtf,
        warm_init_ms,
        p50_ms,
        p95_ms,
        peak_rss_mb,
        categories,
        clips,
    }
}

fn evaluate_clip(
    clip: &LoadedClip,
    hypothesis: String,
    detected_language: Option<String>,
    wall_ms: f64,
) -> ClipResult {
    let w = compute_wer(&clip.meta.reference_text, &hypothesis);
    let rw = compute_raw_wer(&clip.meta.reference_text, &hypothesis);
    let c = compute_cer(&clip.meta.reference_text, &hypothesis);
    let is_silence = clip.meta.reference_text.trim().is_empty();
    let hallucinated_on_silence = is_silence && !normalize_for_wer(&hypothesis).is_empty();
    ClipResult {
        id: clip.meta.id.clone(),
        category: clip.meta.category.clone(),
        expected_language: clip.meta.language.clone(),
        detected_language,
        audio_ms: clip.duration_ms,
        wall_ms,
        reference_text: clip.meta.reference_text.clone(),
        hypothesis,
        wer: w.rate,
        raw_wer: rw.rate,
        cer: c.rate,
        edits: w.substitutions_and_edits,
        ref_words: w.reference_len,
        hallucinated_on_silence,
    }
}

fn run_engine_over_clips(
    engine: &dyn SttEngine,
    clips: &[LoadedClip],
    prompt_override: Option<&str>,
    use_clip_hints: bool,
) -> Vec<ClipResult> {
    let meeting_id = MeetingId::new();
    let mut results = Vec::with_capacity(clips.len());
    for clip in clips {
        let frame = AudioFrame {
            speaker: Speaker::SelfUser,
            sample_rate_hz: clip.sample_rate_hz,
            start_ms: 0,
            samples: clip.samples.clone(),
        };
        let hint = if use_clip_hints {
            clip.meta.context_hint.as_deref().or(prompt_override)
        } else {
            prompt_override
        };
        let t0 = Instant::now();
        let hyp = engine
            .transcribe_frame_with_prompt(&meeting_id, &frame, hint)
            .ok()
            .flatten()
            .map(|seg| seg.text)
            .unwrap_or_default();
        let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
        results.push(evaluate_clip(clip, hyp, None, wall_ms));
    }
    results
}

fn format_pct(opt: Option<f64>) -> String {
    match opt {
        Some(v) => format!("{:.1}%", v * 100.0),
        None => "-".to_owned(),
    }
}

pub fn render_markdown(summaries: &[BackendSummary]) -> String {
    let mut out = String::new();
    out.push_str("| Backend | Load ms | RTF | Warm RTF | p50 ms | p95 ms | Peak RSS MB | EN WER | RU WER | Mixed WER | Auto WER | LID acc | Silence hall. |\n");
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for s in summaries {
        let en = s.categories.get("en").and_then(|c| c.wer);
        let ru = s.categories.get("ru").and_then(|c| c.wer);
        let mixed = s.categories.get("mixed_en_ru").and_then(|c| c.wer);
        let auto_wer = s.categories.get("auto_switch").and_then(|c| c.wer);
        let lid_acc = s
            .categories
            .get("auto_switch")
            .and_then(|c| c.auto_lang_accuracy);
        let sil_h: usize = s
            .categories
            .get("silence")
            .map(|c| c.silence_hallucinations)
            .unwrap_or(0);
        let warm = s
            .warm_rtf
            .map(|v| format!("{v:.3}x"))
            .unwrap_or_else(|| "-".to_owned());
        let rss = s
            .peak_rss_mb
            .map(|v| format!("{v:.1}"))
            .unwrap_or_else(|| "-".to_owned());
        out.push_str(&format!(
            "| {} | {:.0} | {:.3}x | {} | {:.0} | {:.0} | {} | {} | {} | {} | {} | {} | {} |\n",
            s.backend,
            s.load_ms,
            s.rtf,
            warm,
            s.p50_ms,
            s.p95_ms,
            rss,
            format_pct(en),
            format_pct(ru),
            format_pct(mixed),
            format_pct(auto_wer),
            format_pct(lid_acc),
            sil_h
        ));
    }
    out
}

pub fn run(
    manifest_path: &str,
    models_dir_override: Option<&str>,
    backends: &str,
    threads: usize,
    format: &str,
    context_prompt: Option<&str>,
) -> Result<()> {
    let manifest_file = Path::new(manifest_path);
    let manifest_dir = manifest_file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let raw = std::fs::read_to_string(manifest_file)
        .with_context(|| format!("read manifest {}", manifest_file.display()))?;
    let specs: Vec<BenchClip> = serde_json::from_str(&raw)
        .with_context(|| format!("parse manifest {}", manifest_file.display()))?;
    if specs.is_empty() {
        bail!("manifest contains no clips");
    }

    let mut clips = Vec::with_capacity(specs.len());
    for spec in specs {
        let p = PathBuf::from(&spec.wav_path);
        let abs_wav = if p.is_absolute() {
            p
        } else {
            manifest_dir.join(p)
        };
        let (sr, samples) = read_wav_pcm16_mono(&abs_wav)?;
        let duration_ms = samples.len() as f64 * 1000.0 / f64::from(sr.max(1));
        clips.push(LoadedClip {
            meta: spec,
            abs_wav,
            sample_rate_hz: sr,
            samples,
            duration_ms,
        });
    }

    let models_dir = match models_dir_override {
        Some(raw_dir) => PathBuf::from(raw_dir),
        None => KhairnPaths::resolve()?.models_dir,
    };

    let want = backends.trim().to_ascii_lowercase();
    let run_whisper = want == "all" || want.contains("whisper");
    let run_tinyasr = want == "all" || want.contains("tinyasr");
    let run_parakeet = want == "all" || want.contains("parakeet");

    let mut summaries = Vec::new();
    let probe_clip = clips
        .iter()
        .find(|c| c.meta.category == "en")
        .unwrap_or(&clips[0]);

    if run_whisper {
        if let Some(bin) = find_whisper_cli() {
            for model_name in [
                "ggml-base.bin",
                "ggml-small.bin",
                "ggml-large-v3-turbo-q5_0.bin",
                "ggml-large-v3-turbo-q8_0.bin",
            ] {
                let model_path = models_dir.join(model_name);
                if !model_path.is_file() {
                    continue;
                }
                let t_load = Instant::now();
                let engine =
                    WhisperCppEngine::new(bin.clone(), model_path.clone())?.with_language("auto");
                let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;
                let rss_args = engine.build_cli_args(&probe_clip.abs_wav);
                let peak_rss_mb = measure_subprocess_peak_rss_mb(&bin, &rss_args);
                let results = run_engine_over_clips(&engine, &clips, None, false);
                summaries.push(build_summary(
                    format!("whisper:{model_name}"),
                    load_ms,
                    None,
                    None,
                    peak_rss_mb,
                    results,
                ));
            }
        }
    }

    if run_tinyasr {
        if let Some(cfg) = discover_tinyasr_runtime(&models_dir) {
            let t_load = Instant::now();
            let base_engine = TinyAsrSttEngine::from_config(&cfg, threads)?;
            let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;
            let rss_after_load = current_process_rss_mb();

            let mut fixed_results = Vec::with_capacity(clips.len());
            let meeting_id = MeetingId::new();
            for clip in &clips {
                let frame = AudioFrame {
                    speaker: Speaker::SelfUser,
                    sample_rate_hz: clip.sample_rate_hz,
                    start_ms: 0,
                    samples: clip.samples.clone(),
                };
                let eng = match clip.meta.language.as_str() {
                    "en" => base_engine.clone().with_language("en"),
                    "ru" => base_engine.clone().with_language("ru"),
                    _ => base_engine.clone().with_language("auto"),
                };
                let t0 = Instant::now();
                let (seg, lang) = eng
                    .transcribe_frame_detailed(&meeting_id, &frame, None)
                    .unwrap_or((None, clip.meta.language.clone()));
                let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                fixed_results.push(evaluate_clip(
                    clip,
                    seg.map(|s| s.text).unwrap_or_default(),
                    Some(lang),
                    wall_ms,
                ));
            }
            let fixed_rss = current_process_rss_mb().or(rss_after_load);
            summaries.push(build_summary(
                "tinyasr:fixed".to_owned(),
                load_ms,
                None,
                Some(load_ms),
                fixed_rss,
                fixed_results,
            ));

            // Run auto language detection via tinylid without context biasing.
            let mut auto_results = Vec::with_capacity(clips.len());
            for clip in &clips {
                let frame = AudioFrame {
                    speaker: Speaker::SelfUser,
                    sample_rate_hz: clip.sample_rate_hz,
                    start_ms: 0,
                    samples: clip.samples.clone(),
                };
                let t0 = Instant::now();
                let (seg, lang) = base_engine
                    .transcribe_frame_detailed(&meeting_id, &frame, None)
                    .unwrap_or((None, "en".to_owned()));
                let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                auto_results.push(evaluate_clip(
                    clip,
                    seg.map(|s| s.text).unwrap_or_default(),
                    Some(lang),
                    wall_ms,
                ));
            }
            let auto_rss = current_process_rss_mb();
            summaries.push(build_summary(
                "tinyasr:auto".to_owned(),
                load_ms,
                None,
                Some(load_ms),
                auto_rss,
                auto_results,
            ));

            let has_ctx =
                context_prompt.is_some() || clips.iter().any(|c| c.meta.context_hint.is_some());
            if has_ctx {
                let mut ctx_results = Vec::with_capacity(clips.len());
                for clip in &clips {
                    let frame = AudioFrame {
                        speaker: Speaker::SelfUser,
                        sample_rate_hz: clip.sample_rate_hz,
                        start_ms: 0,
                        samples: clip.samples.clone(),
                    };
                    let hint = clip.meta.context_hint.as_deref().or(context_prompt);
                    let t0 = Instant::now();
                    let (seg, lang) = base_engine
                        .transcribe_frame_detailed(&meeting_id, &frame, hint)
                        .unwrap_or((None, "en".to_owned()));
                    let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
                    ctx_results.push(evaluate_clip(
                        clip,
                        seg.map(|s| s.text).unwrap_or_default(),
                        Some(lang),
                        wall_ms,
                    ));
                }
                summaries.push(build_summary(
                    "tinyasr:auto+context".to_owned(),
                    load_ms,
                    None,
                    Some(load_ms),
                    current_process_rss_mb(),
                    ctx_results,
                ));
            }
        }
    }

    if run_parakeet {
        if let Some(cfg) = discover_parakeet_runtime(&models_dir) {
            let providers: &[&str] = if cfg!(target_os = "macos") {
                &["cpu", "coreml"]
            } else {
                &["cpu"]
            };
            let wav_refs: Vec<&Path> = clips.iter().map(|c| c.abs_wav.as_path()).collect();
            let total_audio_s: f64 = clips.iter().map(|c| c.duration_ms / 1000.0).sum();
            for provider in providers {
                let t_load = Instant::now();
                let engine = ParakeetSttEngine::new(cfg.clone())?
                    .with_provider(*provider)
                    .with_threads(threads);
                let load_ms = t_load.elapsed().as_secs_f64() * 1000.0;
                let rss_args = khairn_stt::build_parakeet_cli_args(
                    engine.config(),
                    provider,
                    threads,
                    &[probe_clip.abs_wav.as_path()],
                );
                let peak_rss_mb =
                    measure_subprocess_peak_rss_mb(&engine.config().binary_path, &rss_args);

                let batch = match engine.transcribe_wav_batch(&wav_refs) {
                    Ok(v) => v,
                    Err(err) => {
                        eprintln!("warning: parakeet:{provider} failed: {err}");
                        continue;
                    }
                };
                let warm_rtf = batch
                    .decode_seconds
                    .and_then(|d| (total_audio_s > 0.0).then_some(d / total_audio_s));
                let warm_init_ms = batch.init_seconds.map(|v| v * 1000.0);

                // Measure single-clip cold per-utterance latency via SttEngine trait.
                let results = run_engine_over_clips(&engine, &clips, None, false);
                summaries.push(build_summary(
                    format!("parakeet-v3:{provider}"),
                    load_ms,
                    warm_rtf,
                    warm_init_ms,
                    peak_rss_mb,
                    results,
                ));
            }
        }
    }

    if summaries.is_empty() {
        bail!(
            "no runnable STT backends found in {} (requested: {backends})",
            models_dir.display()
        );
    }

    match format.trim().to_ascii_lowercase().as_str() {
        "json" => println!("{}", serde_json::to_string_pretty(&summaries)?),
        "table" | "markdown" => print!("{}", render_markdown(&summaries)),
        other => bail!("unsupported format '{other}' (expected markdown, json, or table)"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pcm16_wav_with_fllr(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
        let data_bytes = (samples.len() * 2) as u32;
        let fllr_payload = vec![0u8; 32];
        let fmt_chunk_len = 16u32;
        let total_size =
            4 + (8 + fmt_chunk_len) + (8 + fllr_payload.len() as u32) + (8 + data_bytes);
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&total_size.to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&fmt_chunk_len.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&1u16.to_le_bytes()); // mono
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"FLLR");
        out.extend_from_slice(&(fllr_payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&fllr_payload);
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_bytes.to_le_bytes());
        for s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn given_wav_with_fllr_padding_chunk_when_parsed_then_reads_pcm16_samples() {
        let wav = make_pcm16_wav_with_fllr(16_000, &[0, 16383, -16383, 0]);
        let Ok((sr, samples)) = parse_wav_pcm16_mono_bytes(&wav) else {
            panic!("failed parsing wav with FLLR");
        };
        assert_eq!(sr, 16_000);
        assert_eq!(samples.len(), 4);
        assert!(samples[1] > 0.49 && samples[1] < 0.51);
        assert!(samples[2] < -0.49 && samples[2] > -0.51);
    }

    #[test]
    fn given_time_stderr_when_parsed_then_extracts_peak_rss_mb() {
        let mac = "  134217728  maximum resident set size\n";
        assert_eq!(parse_peak_rss_mb_from_time_stderr(mac), Some(128.0));

        let linux = "  Maximum resident set size (kbytes): 65536\n";
        assert_eq!(parse_peak_rss_mb_from_time_stderr(linux), Some(64.0));
    }

    #[test]
    fn given_summary_when_rendered_as_markdown_then_contains_expected_columns() {
        let summary = build_summary(
            "mock".to_owned(),
            12.0,
            Some(0.08),
            Some(50.0),
            Some(120.5),
            vec![ClipResult {
                id: "en1".to_owned(),
                category: "en".to_owned(),
                expected_language: "en".to_owned(),
                detected_language: Some("en".to_owned()),
                audio_ms: 2_000.0,
                wall_ms: 200.0,
                reference_text: "hello world".to_owned(),
                hypothesis: "hello world".to_owned(),
                wer: 0.0,
                raw_wer: 0.0,
                cer: 0.0,
                edits: 0,
                ref_words: 2,
                hallucinated_on_silence: false,
            }],
        );
        let md = render_markdown(&[summary]);
        assert!(md.contains("| mock | 12 | 0.100x | 0.080x | 200 | 200 | 120.5 | 0.0% |"));
    }
}
