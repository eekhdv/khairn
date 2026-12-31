use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use flate2::read::GzDecoder;
use khairn_domain::{
    HardwareProfile, HardwareProfileProbe, InstalledModel, SettingsRepository, UserSettings,
};
use khairn_inference::{
    default_embedding_gguf_filename, default_gguf_filename, default_litert_embedding_filename,
    default_litert_model_filename, default_ollama_model, discover_installed_models,
    find_embedding_gguf_model, find_gguf_model_for_profile, find_llama_binary,
    find_llama_embedding_binary, probe_hardware, validate_loopback_endpoint, RuntimeStatus,
};
use khairn_stt::{
    default_whisper_filename, discover_parakeet_runtime, discover_speaker_model,
    discover_tinyasr_runtime, discover_whisper_runtime_for_profile, MIN_VALID_SPEAKER_MODEL_BYTES,
    SPEAKER_MODEL_FILENAME, TINYASR_LID_FILENAME, TINYASR_MODEL_FILENAME, TINYASR_VAD_FILENAME,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::events::{
    emit_models_install_progress, emit_models_status, ModelInstallProgressPayload,
};
use crate::ipc_error::IpcError;

const WHISPER_BASE_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin";
const WHISPER_BASE_BYTES: u64 = 147_951_465;

const WHISPER_PRO_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q8_0.bin";
const WHISPER_PRO_BYTES: u64 = 874_188_075;

const WHISPER_SMALL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin";
const WHISPER_SMALL_BYTES: u64 = 487_601_967;

const GGUF_LITE_URL: &str =
    "https://huggingface.co/ggml-org/Qwen3-1.7B-GGUF/resolve/main/Qwen3-1.7B-Q4_K_M.gguf";
const GGUF_LITE_BYTES: u64 = 1_282_439_264;

const GGUF_BALANCED_URL: &str =
    "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf";
const GGUF_BALANCED_BYTES: u64 = 2_740_937_888;

const GGUF_PRO_URL: &str =
    "https://huggingface.co/Qwen/Qwen3-8B-GGUF/resolve/main/Qwen3-8B-Q4_K_M.gguf";
const GGUF_PRO_BYTES: u64 = 5_027_783_488;

const EMBEDDING_GGUF_URL: &str =
    "https://huggingface.co/ggml-org/embeddinggemma-300M-GGUF/resolve/main/embeddinggemma-300M-Q8_0.gguf";
const EMBEDDING_GGUF_BYTES: u64 = 333_590_944;
const EMBEDDING_GGUF_SIZE_MB: u64 = 318;

const SPEAKER_MODEL_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/wespeaker_en_voxceleb_resnet34_LM.onnx";
const SPEAKER_MODEL_BYTES: u64 = 26_530_589;
const SPEAKER_MODEL_SHA256: &str =
    "ce2c5db3fb2c438f1d58de35577c951bc27ea0d41ef74968de4a480a1a59e39b";
const SPEAKER_MODEL_SIZE_MB: u64 = 25;

const TINYASR_MODEL_URL: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/en-ru-uk.tzf.gz";
const TINYASR_MODEL_GZ_BYTES: u64 = 33_400_935;
const MIN_VALID_TINYASR_MODEL_BYTES: u64 = 20_000_000;
const TINYASR_MODEL_SIZE_MB: u64 = 32;

const TINYASR_VAD_URL: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/silero_vad.onnx.gz";
const TINYASR_VAD_GZ_BYTES: u64 = 1_936_861;
const MIN_VALID_TINYASR_VAD_BYTES: u64 = 1_000_000;
const TINYASR_VAD_SIZE_MB: u64 = 2;

const TINYASR_LID_URL: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/tinylid.bin.gz";
const TINYASR_LID_GZ_BYTES: u64 = 3_878_012;
const MIN_VALID_TINYASR_LID_BYTES: u64 = 2_000_000;
const TINYASR_LID_SIZE_MB: u64 = 4;

const TINYASR_TOTAL_SIZE_MB: u64 =
    TINYASR_MODEL_SIZE_MB + TINYASR_VAD_SIZE_MB + TINYASR_LID_SIZE_MB;

const MIN_VALID_WHISPER_BYTES: u64 = 10_000_000;
const MIN_VALID_GGUF_BYTES: u64 = 50_000_000;
const CURL_POLL_INTERVAL: Duration = Duration::from_millis(250);
const CURL_HEARTBEAT_INTERVAL: Duration = Duration::from_millis(750);

struct TinyAsrComponentSpec {
    filename: &'static str,
    label: &'static str,
    url: &'static str,
    gz_bytes: u64,
    min_uncompressed_bytes: u64,
    size_mb: u64,
}

const TINYASR_COMPONENTS: &[TinyAsrComponentSpec] = &[
    TinyAsrComponentSpec {
        filename: TINYASR_MODEL_FILENAME,
        label: "speech model",
        url: TINYASR_MODEL_URL,
        gz_bytes: TINYASR_MODEL_GZ_BYTES,
        min_uncompressed_bytes: MIN_VALID_TINYASR_MODEL_BYTES,
        size_mb: TINYASR_MODEL_SIZE_MB,
    },
    TinyAsrComponentSpec {
        filename: TINYASR_VAD_FILENAME,
        label: "voice activity model",
        url: TINYASR_VAD_URL,
        gz_bytes: TINYASR_VAD_GZ_BYTES,
        min_uncompressed_bytes: MIN_VALID_TINYASR_VAD_BYTES,
        size_mb: TINYASR_VAD_SIZE_MB,
    },
    TinyAsrComponentSpec {
        filename: TINYASR_LID_FILENAME,
        label: "language detection model",
        url: TINYASR_LID_URL,
        gz_bytes: TINYASR_LID_GZ_BYTES,
        min_uncompressed_bytes: MIN_VALID_TINYASR_LID_BYTES,
        size_mb: TINYASR_LID_SIZE_MB,
    },
];

enum SttPackKind {
    TinyAsrBundle,
    WhisperFile {
        filename: &'static str,
        url: &'static str,
        bytes: u64,
        size_mb: u64,
    },
}

struct ProfilePackSpec {
    profile: HardwareProfile,
    stt: SttPackKind,
    llm_filename: &'static str,
    llm_url: &'static str,
    llm_bytes: u64,
    llm_size_mb: u64,
    embedding_filename: &'static str,
    embedding_url: &'static str,
    embedding_bytes: u64,
    embedding_size_mb: u64,
}

fn pack_spec(profile: HardwareProfile) -> ProfilePackSpec {
    match profile {
        HardwareProfile::Lite => ProfilePackSpec {
            profile,
            stt: SttPackKind::TinyAsrBundle,
            llm_filename: default_gguf_filename(HardwareProfile::Lite),
            llm_url: GGUF_LITE_URL,
            llm_bytes: GGUF_LITE_BYTES,
            llm_size_mb: 1223,
            embedding_filename: default_embedding_gguf_filename(),
            embedding_url: EMBEDDING_GGUF_URL,
            embedding_bytes: EMBEDDING_GGUF_BYTES,
            embedding_size_mb: EMBEDDING_GGUF_SIZE_MB,
        },
        HardwareProfile::Balanced => ProfilePackSpec {
            profile,
            stt: SttPackKind::TinyAsrBundle,
            llm_filename: default_gguf_filename(HardwareProfile::Balanced),
            llm_url: GGUF_BALANCED_URL,
            llm_bytes: GGUF_BALANCED_BYTES,
            llm_size_mb: 2614,
            embedding_filename: default_embedding_gguf_filename(),
            embedding_url: EMBEDDING_GGUF_URL,
            embedding_bytes: EMBEDDING_GGUF_BYTES,
            embedding_size_mb: EMBEDDING_GGUF_SIZE_MB,
        },
        HardwareProfile::Pro => ProfilePackSpec {
            profile,
            stt: SttPackKind::WhisperFile {
                filename: default_whisper_filename(HardwareProfile::Pro),
                url: WHISPER_PRO_URL,
                bytes: WHISPER_PRO_BYTES,
                size_mb: 834,
            },
            llm_filename: default_gguf_filename(HardwareProfile::Pro),
            llm_url: GGUF_PRO_URL,
            llm_bytes: GGUF_PRO_BYTES,
            llm_size_mb: 4795,
            embedding_filename: default_embedding_gguf_filename(),
            embedding_url: EMBEDDING_GGUF_URL,
            embedding_bytes: EMBEDDING_GGUF_BYTES,
            embedding_size_mb: EMBEDDING_GGUF_SIZE_MB,
        },
    }
}

fn is_valid_local_file(path: &Path, min_bytes: u64) -> bool {
    std::fs::symlink_metadata(path)
        .map(|meta| !meta.file_type().is_symlink() && meta.is_file() && meta.len() >= min_bytes)
        .unwrap_or(false)
}

fn verify_gguf_magic(path: &Path) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic).is_ok() && &magic == b"GGUF"
}

fn part_file_bytes(models_dir: &Path, filename: &str, expected_bytes: u64) -> u64 {
    let part_path = models_dir.join(format!(".{filename}.part"));
    std::fs::metadata(part_path)
        .map(|m| m.len().min(expected_bytes))
        .unwrap_or(0)
}

fn simple_progress(
    target: &str,
    stage: &str,
    message: String,
    error: Option<String>,
) -> ModelInstallProgressPayload {
    ModelInstallProgressPayload {
        target: target.to_owned(),
        stage: stage.to_owned(),
        message,
        error,
        downloaded_bytes: None,
        total_bytes: None,
        percent: None,
        speed_mbps: None,
    }
}

fn cancelled_error() -> IpcError {
    IpcError {
        code: "CANCELLED".to_owned(),
        message: "Download paused. Click Install anytime to resume.".to_owned(),
        retryable: true,
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopbackEndpointInput {
    pub url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectProfileInput {
    pub profile: HardwareProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelInstallTarget {
    WhisperBase,
    WhisperSmall,
    OllamaRecommended,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallModelInput {
    pub target: ModelInstallTarget,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInstallResponse {
    pub installed: bool,
    pub target: String,
    pub message: String,
    pub installed_path: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelInstallResponse {
    pub cancelled: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilePackStatus {
    pub profile: HardwareProfile,
    pub stt_installed: bool,
    pub llm_installed: bool,
    pub embedding_installed: bool,
    pub diarizer_installed: bool,
    pub fully_installed: bool,
    pub total_size_mb: u64,
    pub missing_size_mb: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedModelResponse {
    pub imported: bool,
    pub filename: Option<String>,
    pub models: Vec<InstalledModel>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenModelsFolderResponse {
    pub opened: bool,
}

fn build_status_from_parts(
    models_dir: &Path,
    scheduler: &khairn_inference::InferenceScheduler,
    settings: &UserSettings,
) -> RuntimeStatus {
    let active_backend = if settings.loopback_endpoint.is_some() {
        format!("ollama:{}", default_ollama_model(settings.active_profile))
    } else {
        let litert_name = default_litert_model_filename(settings.active_profile);
        if models_dir.join(litert_name).is_file() {
            format!("litert-lm:{litert_name}")
        } else if let (Some(_), Some(gguf)) = (
            find_llama_binary(),
            find_gguf_model_for_profile(models_dir, settings.active_profile),
        ) {
            let name = gguf
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("local.gguf");
            format!("llama-cpp:{name}")
        } else {
            "mock-local".to_owned()
        }
    };
    let stt_ready = discover_tinyasr_runtime(models_dir).is_some()
        || discover_whisper_runtime_for_profile(models_dir, settings.active_profile).is_some()
        || discover_parakeet_runtime(models_dir).is_some();
    let llm_ready = active_backend != "mock-local";
    let embedder_ready = settings.loopback_endpoint.is_some()
        || (find_llama_embedding_binary().is_some()
            && find_embedding_gguf_model(models_dir).is_some())
        || models_dir
            .join(default_litert_embedding_filename())
            .is_file();
    let diarizer_ready = discover_speaker_model(models_dir).is_some();
    let snap = scheduler.snapshot();
    RuntimeStatus {
        active_profile: settings.active_profile,
        active_backend,
        stt_ready,
        llm_ready,
        embedder_ready,
        diarizer_ready,
        scheduler_depth: snap.total,
        scheduler: snap,
    }
}

pub(crate) fn build_runtime_status(state: &AppState, settings: &UserSettings) -> RuntimeStatus {
    build_status_from_parts(&state.paths.models_dir, &state.scheduler, settings)
}

fn find_binary(candidates: &[&str], names: &[&str]) -> Option<PathBuf> {
    for candidate in candidates {
        let p = PathBuf::from(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn ensure_brew_formula(
    app: &AppHandle,
    target_key: &str,
    formula: &str,
    display_name: &str,
    binary_candidates: &[&str],
    binary_names: &[&str],
) -> Result<(), IpcError> {
    if find_binary(binary_candidates, binary_names).is_some() {
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        let Some(brew) = find_binary(
            &["/opt/homebrew/bin/brew", "/usr/local/bin/brew"],
            &["brew"],
        ) else {
            return Err(IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: format!(
                    "{display_name} is not installed and Homebrew was not found. Install {formula} and retry."
                ),
                retryable: false,
            });
        };
        emit_models_install_progress(
            app,
            simple_progress(
                target_key,
                "installingBinary",
                format!("Installing {display_name} via Homebrew..."),
                None,
            ),
        );
        let output = Command::new(&brew)
            .args(["install", formula])
            .output()
            .map_err(|err| IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: format!("Failed to run Homebrew: {err}"),
                retryable: true,
            })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: format!("Homebrew {formula} install failed: {}", stderr.trim()),
                retryable: true,
            });
        }
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        let _ = target_key;
        Err(IpcError {
            code: "MODEL_NOT_INSTALLED".to_owned(),
            message: format!(
                "{display_name} binary not found. Install {formula} from your package manager and retry."
            ),
            retryable: false,
        })
    }
}

fn ensure_whisper_binary(app: &AppHandle, target_key: &str) -> Result<(), IpcError> {
    ensure_brew_formula(
        app,
        target_key,
        "whisper-cpp",
        "whisper.cpp",
        &[
            "/opt/homebrew/bin/whisper-cli",
            "/usr/local/bin/whisper-cli",
            "/usr/bin/whisper-cli",
            "/opt/homebrew/bin/whisper-cpp",
            "/usr/local/bin/whisper-cpp",
        ],
        &["whisper-cli", "whisper-cpp"],
    )
}

fn ensure_llama_binary(app: &AppHandle, target_key: &str) -> Result<(), IpcError> {
    ensure_brew_formula(
        app,
        target_key,
        "llama.cpp",
        "llama.cpp",
        &[
            "/opt/homebrew/bin/llama-completion",
            "/usr/local/bin/llama-completion",
            "/usr/bin/llama-completion",
            "/opt/homebrew/bin/llama-cli",
            "/usr/local/bin/llama-cli",
            "/usr/bin/llama-cli",
        ],
        &["llama-completion", "llama-cli"],
    )
}

fn ensure_llama_embedding_binary(app: &AppHandle, target_key: &str) -> Result<(), IpcError> {
    if find_llama_embedding_binary().is_some() {
        return Ok(());
    }
    ensure_brew_formula(
        app,
        target_key,
        "llama.cpp",
        "llama-embedding",
        &[
            "/opt/homebrew/bin/llama-embedding",
            "/usr/local/bin/llama-embedding",
            "/usr/bin/llama-embedding",
        ],
        &["llama-embedding"],
    )
}

fn emit_download_progress(
    app: &AppHandle,
    target_key: &str,
    label: &str,
    downloaded: u64,
    total_bytes: u64,
    speed_mbps: Option<f32>,
) {
    let percent = downloaded
        .saturating_mul(100)
        .checked_div(total_bytes)
        .map(|pct| u8::try_from(pct.min(99)).unwrap_or(99));
    emit_models_install_progress(
        app,
        ModelInstallProgressPayload {
            target: target_key.to_owned(),
            stage: "downloading".to_owned(),
            message: format!("Downloading {label}..."),
            error: None,
            downloaded_bytes: Some(downloaded),
            total_bytes: (total_bytes > 0).then_some(total_bytes),
            percent,
            speed_mbps,
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn run_curl_with_progress(
    app: &AppHandle,
    curl: &Path,
    target_key: &str,
    label: &str,
    url: &str,
    part_path: &Path,
    expected_bytes: u64,
    cancel_flag: &AtomicBool,
    use_resume: bool,
) -> Result<(Option<i32>, String), IpcError> {
    let mut cmd = Command::new(curl);
    cmd.arg("-fL");
    if use_resume {
        cmd.args(["-C", "-"]);
    }
    cmd.args([
        "--silent",
        "--show-error",
        "--connect-timeout",
        "15",
        "--speed-time",
        "30",
        "--speed-limit",
        "1024",
        "-o",
    ])
    .arg(part_path)
    .arg(url)
    .stdout(Stdio::null())
    .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Failed to start download: {err}"),
        retryable: true,
    })?;

    let initial_bytes = std::fs::metadata(part_path).map(|m| m.len()).unwrap_or(0);
    let mut last_reported_bytes = initial_bytes;
    let mut last_emit = Instant::now();
    let mut speed_window_start = Instant::now();
    let mut speed_window_bytes = initial_bytes;
    let mut current_speed_mbps: Option<f32> = None;

    emit_download_progress(app, target_key, label, initial_bytes, expected_bytes, None);

    loop {
        if cancel_flag.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(cancelled_error());
        }

        match child.try_wait() {
            Ok(Some(status)) => {
                let mut stderr_text = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = stderr.read_to_string(&mut stderr_text);
                }
                return Ok((status.code(), stderr_text.trim().to_owned()));
            }
            Ok(None) => {
                let downloaded = std::fs::metadata(part_path).map(|m| m.len()).unwrap_or(0);
                let window_elapsed = speed_window_start.elapsed().as_secs_f32();
                if window_elapsed >= 1.0 {
                    let delta = downloaded.saturating_sub(speed_window_bytes) as f32;
                    let instant_mbps = (delta / window_elapsed) / (1024.0 * 1024.0);
                    current_speed_mbps = Some(match current_speed_mbps {
                        Some(prev) => prev * 0.5 + instant_mbps * 0.5,
                        None => instant_mbps,
                    });
                    speed_window_start = Instant::now();
                    speed_window_bytes = downloaded;
                }
                if downloaded != last_reported_bytes
                    || last_emit.elapsed() >= CURL_HEARTBEAT_INTERVAL
                {
                    emit_download_progress(
                        app,
                        target_key,
                        label,
                        downloaded,
                        expected_bytes,
                        current_speed_mbps,
                    );
                    last_reported_bytes = downloaded;
                    last_emit = Instant::now();
                }
                thread::sleep(CURL_POLL_INTERVAL);
            }
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(IpcError {
                    code: "STORAGE_IO_ERROR".to_owned(),
                    message: format!("Failed monitoring download: {err}"),
                    retryable: true,
                });
            }
        }
    }
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Pure-Rust streaming FIPS 180-4 SHA-256 hasher (zero extra dependencies, `#![forbid(unsafe_code)]`).
struct Sha256Hasher {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Sha256Hasher {
    fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, slot) in w.iter_mut().take(16).enumerate() {
            let off = i * 4;
            *slot =
                u32::from_be_bytes([block[off], block[off + 1], block[off + 2], block[off + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = need.min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                Self::compress(&mut self.state, &self.buf);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            Self::compress(&mut self.state, &block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            Self::compress(&mut self.state, &self.buf);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        Self::compress(&mut self.state, &self.buf);

        let mut out = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write;
            let _ = write!(&mut out, "{word:08x}");
        }
        out
    }
}

fn sha256_file_hex(path: &Path) -> Result<String, IpcError> {
    let mut file = std::fs::File::open(path).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to open downloaded file for checksum verification: {err}"),
        retryable: true,
    })?;
    let mut hasher = Sha256Hasher::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        match file.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => hasher.update(&chunk[..n]),
            Err(err) => {
                return Err(IpcError {
                    code: "STORAGE_IO_ERROR".to_owned(),
                    message: format!("Unable to read downloaded file for checksum check: {err}"),
                    retryable: true,
                });
            }
        }
    }
    Ok(hasher.finalize_hex())
}

fn verify_downloaded_file_integrity(
    part_path: &Path,
    expected_bytes: u64,
    min_bytes: u64,
    expected_sha256: Option<&str>,
) -> Result<u64, IpcError> {
    let meta = std::fs::metadata(part_path).map_err(|err| {
        let _ = std::fs::remove_file(part_path);
        IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Unable to verify downloaded file: {err}"),
            retryable: true,
        }
    })?;
    if meta.len() < min_bytes {
        let _ = std::fs::remove_file(part_path);
        return Err(IpcError {
            code: "MODEL_NOT_INSTALLED".to_owned(),
            message: "Downloaded model file appears incomplete.".to_owned(),
            retryable: true,
        });
    }
    if let Some(expected_hex) = expected_sha256 {
        if expected_bytes > 0 && meta.len() != expected_bytes {
            let _ = std::fs::remove_file(part_path);
            return Err(IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: "Downloaded model size did not match expected checksum metadata. Click Install to retry.".to_owned(),
                retryable: true,
            });
        }
        let actual_hex = match sha256_file_hex(part_path) {
            Ok(hex) => hex,
            Err(err) => {
                let _ = std::fs::remove_file(part_path);
                return Err(err);
            }
        };
        if !actual_hex.eq_ignore_ascii_case(expected_hex) {
            let _ = std::fs::remove_file(part_path);
            return Err(IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: "Downloaded model failed SHA-256 integrity check. Click Install to retry."
                    .to_owned(),
                retryable: true,
            });
        }
    }
    Ok(meta.len())
}

#[allow(clippy::too_many_arguments)]
fn download_model_file(
    app: &AppHandle,
    target_key: &str,
    models_dir: &Path,
    filename: &str,
    label: &str,
    url: &str,
    expected_bytes: u64,
    min_bytes: u64,
    expected_sha256: Option<&str>,
    cancel_flag: &AtomicBool,
) -> Result<PathBuf, IpcError> {
    if cancel_flag.load(Ordering::Acquire) {
        return Err(cancelled_error());
    }

    std::fs::create_dir_all(models_dir).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to create models folder: {err}"),
        retryable: false,
    })?;
    let final_path = models_dir.join(filename);
    if is_valid_local_file(&final_path, min_bytes) {
        return Ok(final_path);
    }

    let part_path = models_dir.join(format!(".{filename}.part"));
    if expected_bytes > 0 {
        let existing_len = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
        if existing_len > expected_bytes {
            let _ = std::fs::remove_file(&part_path);
        }
    }

    let curl =
        find_binary(&["/usr/bin/curl", "/opt/homebrew/bin/curl"], &["curl"]).ok_or_else(|| {
            IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: "curl is required to download local model files.".to_owned(),
                retryable: false,
            }
        })?;

    let (mut exit_code, mut stderr_text) = run_curl_with_progress(
        app,
        &curl,
        target_key,
        label,
        url,
        &part_path,
        expected_bytes,
        cancel_flag,
        true,
    )?;

    // curl exit code 33 = HTTP range request unsupported / stale partial file; restart cleanly.
    if exit_code == Some(33) {
        let _ = std::fs::remove_file(&part_path);
        let retry = run_curl_with_progress(
            app,
            &curl,
            target_key,
            label,
            url,
            &part_path,
            expected_bytes,
            cancel_flag,
            false,
        )?;
        exit_code = retry.0;
        stderr_text = retry.1;
    }

    if exit_code != Some(0) {
        let detail = if stderr_text.is_empty() {
            format!("curl exited with code {:?}", exit_code)
        } else {
            stderr_text
        };
        return Err(IpcError {
            code: "MODEL_NOT_INSTALLED".to_owned(),
            message: format!("Download failed: {detail}"),
            retryable: true,
        });
    }

    let verified_len =
        verify_downloaded_file_integrity(&part_path, expected_bytes, min_bytes, expected_sha256)?;
    if filename.to_ascii_lowercase().ends_with(".gguf") && !verify_gguf_magic(&part_path) {
        let _ = std::fs::remove_file(&part_path);
        return Err(IpcError {
            code: "MODEL_NOT_INSTALLED".to_owned(),
            message: "Downloaded GGUF model failed integrity check. Click Install to retry."
                .to_owned(),
            retryable: true,
        });
    }

    std::fs::rename(&part_path, &final_path).map_err(|err| {
        let _ = std::fs::remove_file(&part_path);
        IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Unable to save downloaded model: {err}"),
            retryable: false,
        }
    })?;

    emit_models_install_progress(
        app,
        ModelInstallProgressPayload {
            target: target_key.to_owned(),
            stage: "downloading".to_owned(),
            message: format!("Finished {label}."),
            error: None,
            downloaded_bytes: Some(verified_len),
            total_bytes: Some(expected_bytes.max(verified_len)),
            percent: Some(100),
            speed_mbps: None,
        },
    );

    Ok(final_path)
}

fn pull_ollama_models(
    app: &AppHandle,
    target_key: &str,
    profile: HardwareProfile,
) -> Result<String, IpcError> {
    let Some(ollama) = find_binary(
        &[
            "/opt/homebrew/bin/ollama",
            "/usr/local/bin/ollama",
            "/usr/bin/ollama",
        ],
        &["ollama"],
    ) else {
        return Err(IpcError {
            code: "MODEL_NOT_INSTALLED".to_owned(),
            message: "Ollama is not installed yet. Install Ollama from ollama.com, then try again."
                .to_owned(),
            retryable: false,
        });
    };
    let llm_model = default_ollama_model(profile);
    for model in [llm_model, "embeddinggemma"] {
        emit_models_install_progress(
            app,
            simple_progress(
                target_key,
                "pulling",
                format!("Pulling {model} via Ollama..."),
                None,
            ),
        );
        let output = Command::new(&ollama)
            .args(["pull", model])
            .output()
            .map_err(|err| IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: format!("Failed to run ollama pull {model}: {err}"),
                retryable: true,
            })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: format!("ollama pull {model} failed: {}", stderr.trim()),
                retryable: true,
            });
        }
    }
    Ok(format!("Pulled {llm_model} and embeddinggemma locally."))
}

fn decompress_gzip_file_atomically(
    gz_path: &Path,
    dest_path: &Path,
    min_uncompressed_bytes: u64,
) -> Result<u64, IpcError> {
    let parent = dest_path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to create destination folder: {err}"),
        retryable: false,
    })?;
    let name = dest_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("model");
    let tmp_path = parent.join(format!(".{name}.tmp"));

    let src = std::fs::File::open(gz_path).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to open compressed model: {err}"),
        retryable: true,
    })?;
    let mut decoder = GzDecoder::new(src);
    let mut out = std::fs::File::create(&tmp_path).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to create temp file: {err}"),
        retryable: false,
    })?;

    let copied = match std::io::copy(&mut decoder, &mut out) {
        Ok(n) => n,
        Err(err) => {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: format!("Failed decompressing downloaded model: {err}"),
                retryable: true,
            });
        }
    };
    if copied < min_uncompressed_bytes {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(IpcError {
            code: "MODEL_NOT_INSTALLED".to_owned(),
            message: "Decompressed model file appears incomplete.".to_owned(),
            retryable: true,
        });
    }
    drop(out);

    std::fs::rename(&tmp_path, dest_path).map_err(|err| {
        let _ = std::fs::remove_file(&tmp_path);
        IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Unable to save decompressed model: {err}"),
            retryable: false,
        }
    })?;

    Ok(copied)
}

#[allow(clippy::too_many_arguments)]
fn download_gzip_model_file(
    app: &AppHandle,
    target_key: &str,
    models_dir: &Path,
    filename: &str,
    label: &str,
    url: &str,
    expected_gz_bytes: u64,
    min_uncompressed_bytes: u64,
    cancel_flag: &AtomicBool,
) -> Result<PathBuf, IpcError> {
    if cancel_flag.load(Ordering::Acquire) {
        return Err(cancelled_error());
    }
    std::fs::create_dir_all(models_dir).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to create models folder: {err}"),
        retryable: false,
    })?;
    let final_path = models_dir.join(filename);
    if is_valid_local_file(&final_path, min_uncompressed_bytes) {
        return Ok(final_path);
    }

    let part_name = format!("{filename}.gz");
    let part_path = models_dir.join(format!(".{part_name}.part"));
    if expected_gz_bytes > 0 {
        let existing_len = std::fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
        if existing_len > expected_gz_bytes {
            let _ = std::fs::remove_file(&part_path);
        }
    }

    let curl =
        find_binary(&["/usr/bin/curl", "/opt/homebrew/bin/curl"], &["curl"]).ok_or_else(|| {
            IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: "curl is required to download local model files.".to_owned(),
                retryable: false,
            }
        })?;

    let (mut exit_code, mut stderr_text) = run_curl_with_progress(
        app,
        &curl,
        target_key,
        label,
        url,
        &part_path,
        expected_gz_bytes,
        cancel_flag,
        true,
    )?;

    if exit_code == Some(33) {
        let _ = std::fs::remove_file(&part_path);
        let retry = run_curl_with_progress(
            app,
            &curl,
            target_key,
            label,
            url,
            &part_path,
            expected_gz_bytes,
            cancel_flag,
            false,
        )?;
        exit_code = retry.0;
        stderr_text = retry.1;
    }

    if exit_code != Some(0) {
        let detail = if stderr_text.is_empty() {
            format!("curl exited with code {:?}", exit_code)
        } else {
            stderr_text
        };
        return Err(IpcError {
            code: "MODEL_NOT_INSTALLED".to_owned(),
            message: format!("Download failed: {detail}"),
            retryable: true,
        });
    }

    let unpacked_bytes =
        decompress_gzip_file_atomically(&part_path, &final_path, min_uncompressed_bytes)?;
    let _ = std::fs::remove_file(&part_path);

    emit_models_install_progress(
        app,
        ModelInstallProgressPayload {
            target: target_key.to_owned(),
            stage: "downloading".to_owned(),
            message: format!("Finished {label}."),
            error: None,
            downloaded_bytes: Some(expected_gz_bytes.max(1)),
            total_bytes: Some(expected_gz_bytes.max(1)),
            percent: Some(100),
            speed_mbps: None,
        },
    );
    let _ = unpacked_bytes;
    Ok(final_path)
}

fn pick_model_file() -> Result<Option<PathBuf>, IpcError> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("/usr/bin/osascript")
            .args([
                "-e",
                "POSIX path of (choose file with prompt \"Select a local TinyASR (.tzf), Whisper, GGUF, or LiteRT-LM model file\")",
            ])
            .output()
            .map_err(|err| IpcError {
                code: "STORAGE_IO_ERROR".to_owned(),
                message: format!("Unable to open file picker: {err}"),
                retryable: false,
            })?;
        if !output.status.success() {
            return Ok(None);
        }
        let chosen = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if chosen.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PathBuf::from(chosen)))
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(output) = Command::new("zenity")
            .args(["--file-selection", "--title=Select local model file"])
            .output()
        {
            if output.status.success() {
                let chosen = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                return Ok((!chosen.is_empty()).then(|| PathBuf::from(chosen)));
            }
            return Ok(None);
        }
        if let Ok(output) = Command::new("kdialog").args(["--getopenfilename"]).output() {
            if output.status.success() {
                let chosen = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                return Ok((!chosen.is_empty()).then(|| PathBuf::from(chosen)));
            }
            return Ok(None);
        }
        Ok(None)
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Ok(None)
    }
}

fn begin_install_cancel_flag(state: &AppState) -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = state.model_install_cancel.lock() {
        if let Some(ref prev) = *guard {
            prev.store(true, Ordering::Release);
        }
        *guard = Some(Arc::clone(&flag));
    }
    flag
}

fn clear_install_cancel_flag(state: &AppState, current: &Arc<AtomicBool>) {
    if let Ok(mut guard) = state.model_install_cancel.lock() {
        if let Some(ref active) = *guard {
            if Arc::ptr_eq(active, current) {
                *guard = None;
            }
        }
    }
}

fn emit_install_outcome(
    app: &AppHandle,
    target_key: &str,
    result: &Result<ModelInstallResponse, IpcError>,
) {
    match result {
        Ok(resp) => {
            emit_models_install_progress(
                app,
                ModelInstallProgressPayload {
                    target: target_key.to_owned(),
                    stage: "done".to_owned(),
                    message: resp.message.clone(),
                    error: None,
                    downloaded_bytes: None,
                    total_bytes: None,
                    percent: Some(100),
                    speed_mbps: None,
                },
            );
        }
        Err(err) if err.code == "CANCELLED" => {
            emit_models_install_progress(
                app,
                simple_progress(target_key, "cancelled", err.message.clone(), None),
            );
        }
        Err(err) => {
            emit_models_install_progress(
                app,
                simple_progress(
                    target_key,
                    "error",
                    err.message.clone(),
                    Some(err.message.clone()),
                ),
            );
        }
    }
}

#[tauri::command]
pub fn models_get_hardware_probe() -> HardwareProfileProbe {
    probe_hardware()
}

#[tauri::command]
pub fn models_list(state: State<'_, AppState>) -> Vec<InstalledModel> {
    discover_installed_models(&state.paths.models_dir)
}

pub(crate) fn compute_profile_packs(
    models_dir: &Path,
    has_whisper_bin: bool,
    has_llama_bin: bool,
    has_llama_embedding_bin: bool,
) -> Vec<ProfilePackStatus> {
    [
        HardwareProfile::Lite,
        HardwareProfile::Balanced,
        HardwareProfile::Pro,
    ]
    .into_iter()
    .map(|profile| {
        let spec = pack_spec(profile);
        let (stt_installed, stt_total_mb, stt_missing_mb) = match spec.stt {
            SttPackKind::TinyAsrBundle => {
                let mut all_present = true;
                let mut missing_mb = 0u64;
                for comp in TINYASR_COMPONENTS {
                    let ok = is_valid_local_file(
                        &models_dir.join(comp.filename),
                        comp.min_uncompressed_bytes,
                    );
                    if !ok {
                        all_present = false;
                        let part = part_file_bytes(
                            models_dir,
                            &format!("{}.gz", comp.filename),
                            comp.gz_bytes,
                        );
                        missing_mb += comp.size_mb.saturating_sub(part / (1024 * 1024));
                    }
                }
                (all_present, TINYASR_TOTAL_SIZE_MB, missing_mb)
            }
            SttPackKind::WhisperFile {
                filename,
                bytes,
                size_mb,
                ..
            } => {
                let ok = has_whisper_bin
                    && is_valid_local_file(&models_dir.join(filename), MIN_VALID_WHISPER_BYTES);
                let missing = if ok {
                    0
                } else {
                    let partial = part_file_bytes(models_dir, filename, bytes);
                    size_mb.saturating_sub(partial / (1024 * 1024))
                };
                (ok, size_mb, missing)
            }
        };
        let llm_installed = has_llama_bin
            && is_valid_local_file(&models_dir.join(spec.llm_filename), MIN_VALID_GGUF_BYTES);
        let embedding_installed = has_llama_embedding_bin
            && (is_valid_local_file(
                &models_dir.join(spec.embedding_filename),
                MIN_VALID_GGUF_BYTES,
            ) || find_embedding_gguf_model(models_dir)
                .is_some_and(|p| is_valid_local_file(&p, MIN_VALID_GGUF_BYTES)));
        let diarizer_installed = is_valid_local_file(
            &models_dir.join(SPEAKER_MODEL_FILENAME),
            MIN_VALID_SPEAKER_MODEL_BYTES,
        );
        let total_size_mb =
            stt_total_mb + spec.llm_size_mb + spec.embedding_size_mb + SPEAKER_MODEL_SIZE_MB;
        let llm_missing_mb = if llm_installed {
            0
        } else {
            let partial = part_file_bytes(models_dir, spec.llm_filename, spec.llm_bytes);
            spec.llm_size_mb.saturating_sub(partial / (1024 * 1024))
        };
        let embedding_missing_mb = if embedding_installed {
            0
        } else {
            let partial =
                part_file_bytes(models_dir, spec.embedding_filename, spec.embedding_bytes);
            spec.embedding_size_mb
                .saturating_sub(partial / (1024 * 1024))
        };
        let diarizer_missing_mb = if diarizer_installed {
            0
        } else {
            let partial = part_file_bytes(models_dir, SPEAKER_MODEL_FILENAME, SPEAKER_MODEL_BYTES);
            SPEAKER_MODEL_SIZE_MB.saturating_sub(partial / (1024 * 1024))
        };
        ProfilePackStatus {
            profile: spec.profile,
            stt_installed,
            llm_installed,
            embedding_installed,
            diarizer_installed,
            fully_installed: stt_installed
                && llm_installed
                && embedding_installed
                && diarizer_installed,
            total_size_mb,
            missing_size_mb: stt_missing_mb
                + llm_missing_mb
                + embedding_missing_mb
                + diarizer_missing_mb,
        }
    })
    .collect()
}

#[tauri::command]
pub fn models_get_packs(state: State<'_, AppState>) -> Vec<ProfilePackStatus> {
    let has_whisper_bin = find_binary(
        &[
            "/opt/homebrew/bin/whisper-cli",
            "/usr/local/bin/whisper-cli",
            "/usr/bin/whisper-cli",
            "/opt/homebrew/bin/whisper-cpp",
            "/usr/local/bin/whisper-cpp",
        ],
        &["whisper-cli", "whisper-cpp"],
    )
    .is_some();
    let has_llama_bin = find_llama_binary().is_some();
    let has_llama_embedding_bin = find_llama_embedding_binary().is_some();

    compute_profile_packs(
        &state.paths.models_dir,
        has_whisper_bin,
        has_llama_bin,
        has_llama_embedding_bin,
    )
}

#[tauri::command]
pub fn models_get_status(state: State<'_, AppState>) -> Result<RuntimeStatus, IpcError> {
    let settings = state.db.get_settings()?;
    Ok(build_runtime_status(&state, &settings))
}

#[tauri::command]
pub fn models_select_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SelectProfileInput,
) -> Result<UserSettings, IpcError> {
    let mut current = state.db.get_settings()?;
    current.active_profile = input.profile;
    let updated = state.db.update_settings(&current)?;
    emit_models_status(&app, build_runtime_status(&state, &updated));
    Ok(updated)
}

#[tauri::command]
pub fn models_set_loopback_endpoint(
    app: AppHandle,
    state: State<'_, AppState>,
    input: LoopbackEndpointInput,
) -> Result<UserSettings, IpcError> {
    let validated = match input.url {
        Some(ref raw) if !raw.trim().is_empty() => Some(validate_loopback_endpoint(raw)?),
        _ => None,
    };
    let mut current = state.db.get_settings()?;
    current.loopback_endpoint = validated;
    let updated = state.db.update_settings(&current)?;
    emit_models_status(&app, build_runtime_status(&state, &updated));
    crate::commands::kb::spawn_background_embedding_reindex_if_needed(&app);
    Ok(updated)
}

#[tauri::command]
pub fn models_open_folder(
    state: State<'_, AppState>,
) -> Result<OpenModelsFolderResponse, IpcError> {
    std::fs::create_dir_all(&state.paths.models_dir).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to create models folder: {err}"),
        retryable: false,
    })?;

    #[cfg(target_os = "macos")]
    let status = Command::new("/usr/bin/open")
        .arg(&state.paths.models_dir)
        .status();

    #[cfg(target_os = "linux")]
    let status = Command::new("xdg-open")
        .arg(&state.paths.models_dir)
        .status();

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let status: std::io::Result<std::process::ExitStatus> = Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "opening folders is not supported on this OS",
    ));

    match status {
        Ok(exit) if exit.success() => Ok(OpenModelsFolderResponse { opened: true }),
        Ok(exit) => Err(IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("File manager exited with status {exit}."),
            retryable: false,
        }),
        Err(err) => Err(IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Unable to open models folder: {err}"),
            retryable: false,
        }),
    }
}

#[tauri::command]
pub fn models_import_local_file(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ImportedModelResponse, IpcError> {
    let Some(source_path) = pick_model_file()? else {
        return Ok(ImportedModelResponse {
            imported: false,
            filename: None,
            models: discover_installed_models(&state.paths.models_dir),
        });
    };
    let meta = std::fs::symlink_metadata(&source_path).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to inspect selected model file: {err}"),
        retryable: false,
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(IpcError {
            code: "VALIDATION_ERROR".to_owned(),
            message: "Selected model must be a regular local file, not a symlink.".to_owned(),
            retryable: false,
        });
    }
    let Some(filename) = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(ToOwned::to_owned)
    else {
        return Err(IpcError {
            code: "VALIDATION_ERROR".to_owned(),
            message: "Selected model file has an invalid filename.".to_owned(),
            retryable: false,
        });
    };
    std::fs::create_dir_all(&state.paths.models_dir).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to create models folder: {err}"),
        retryable: false,
    })?;
    let lower_name = filename.to_ascii_lowercase();
    let imported_filename = if lower_name.ends_with(".tzf.gz")
        || lower_name.ends_with(".onnx.gz")
        || lower_name.ends_with(".bin.gz")
    {
        let stem = filename
            .strip_suffix(".gz")
            .or_else(|| filename.strip_suffix(".GZ"))
            .unwrap_or(&filename)
            .to_owned();
        let dest = state.paths.models_dir.join(&stem);
        let _ = decompress_gzip_file_atomically(&source_path, &dest, 1_024)?;
        stem
    } else {
        let dest = state.paths.models_dir.join(&filename);
        std::fs::copy(&source_path, &dest).map_err(|err| IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Unable to copy model into Khairn models folder: {err}"),
            retryable: false,
        })?;
        filename
    };
    let settings = state.db.get_settings()?;
    emit_models_status(&app, build_runtime_status(&state, &settings));
    crate::commands::kb::spawn_background_embedding_reindex_if_needed(&app);
    Ok(ImportedModelResponse {
        imported: true,
        filename: Some(imported_filename),
        models: discover_installed_models(&state.paths.models_dir),
    })
}

#[tauri::command]
pub fn models_cancel_install(state: State<'_, AppState>) -> CancelInstallResponse {
    CancelInstallResponse {
        cancelled: state.cancel_active_model_install(),
    }
}

#[tauri::command]
pub async fn models_install_profile(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SelectProfileInput,
) -> Result<ModelInstallResponse, IpcError> {
    let models_dir = state.paths.models_dir.clone();
    let db = state.db.clone();
    let scheduler = state.scheduler.clone();
    let install_lock = Arc::clone(&state.model_install_lock);
    let cancel_flag = begin_install_cancel_flag(&state);
    let profile = input.profile;
    let target_key = format!("profile:{}", profile.as_str());

    let mut current = db.get_settings()?;
    current.active_profile = profile;
    let _ = db.update_settings(&current)?;

    let worker_app = app.clone();
    let worker_target = target_key.clone();
    let worker_cancel = Arc::clone(&cancel_flag);
    let join_res: Result<ModelInstallResponse, IpcError> =
        tauri::async_runtime::spawn_blocking(move || {
            let _guard = install_lock.lock().unwrap_or_else(|e| e.into_inner());
            if worker_cancel.load(Ordering::Acquire) {
                return Err(cancelled_error());
            }
            let spec = pack_spec(profile);

            match spec.stt {
                SttPackKind::TinyAsrBundle => {
                    for comp in TINYASR_COMPONENTS {
                        if worker_cancel.load(Ordering::Acquire) {
                            return Err(cancelled_error());
                        }
                        download_gzip_model_file(
                            &worker_app,
                            &worker_target,
                            &models_dir,
                            comp.filename,
                            comp.label,
                            comp.url,
                            comp.gz_bytes,
                            comp.min_uncompressed_bytes,
                            &worker_cancel,
                        )?;
                    }
                }
                SttPackKind::WhisperFile {
                    filename,
                    url,
                    bytes,
                    ..
                } => {
                    ensure_whisper_binary(&worker_app, &worker_target)?;
                    download_model_file(
                        &worker_app,
                        &worker_target,
                        &models_dir,
                        filename,
                        "speech model",
                        url,
                        bytes,
                        MIN_VALID_WHISPER_BYTES,
                        None,
                        &worker_cancel,
                    )?;
                }
            }

            if worker_cancel.load(Ordering::Acquire) {
                return Err(cancelled_error());
            }

            ensure_llama_binary(&worker_app, &worker_target)?;
            download_model_file(
                &worker_app,
                &worker_target,
                &models_dir,
                spec.llm_filename,
                "notes & Q&A model",
                spec.llm_url,
                spec.llm_bytes,
                MIN_VALID_GGUF_BYTES,
                None,
                &worker_cancel,
            )?;

            if worker_cancel.load(Ordering::Acquire) {
                return Err(cancelled_error());
            }

            ensure_llama_embedding_binary(&worker_app, &worker_target)?;
            download_model_file(
                &worker_app,
                &worker_target,
                &models_dir,
                spec.embedding_filename,
                "knowledge embedding model",
                spec.embedding_url,
                spec.embedding_bytes,
                MIN_VALID_GGUF_BYTES,
                None,
                &worker_cancel,
            )?;

            if worker_cancel.load(Ordering::Acquire) {
                return Err(cancelled_error());
            }

            if !is_valid_local_file(
                &models_dir.join(SPEAKER_MODEL_FILENAME),
                MIN_VALID_SPEAKER_MODEL_BYTES,
            ) {
                download_model_file(
                    &worker_app,
                    &worker_target,
                    &models_dir,
                    SPEAKER_MODEL_FILENAME,
                    "speaker separation model",
                    SPEAKER_MODEL_URL,
                    SPEAKER_MODEL_BYTES,
                    MIN_VALID_SPEAKER_MODEL_BYTES,
                    Some(SPEAKER_MODEL_SHA256),
                    &worker_cancel,
                )?;
            }

            let latest_settings = db.get_settings()?;
            emit_models_status(
                &worker_app,
                build_status_from_parts(&models_dir, &scheduler, &latest_settings),
            );
            Ok(ModelInstallResponse {
                installed: true,
                target: worker_target,
                message: "Local speech, notes, embedding, and speaker models are ready.".to_owned(),
                installed_path: Some(models_dir.to_string_lossy().into_owned()),
            })
        })
        .await
        .map_err(|err| IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Model installation task failed: {err}"),
            retryable: true,
        })?;

    clear_install_cancel_flag(&state, &cancel_flag);
    emit_install_outcome(&app, &target_key, &join_res);
    if join_res.is_ok() {
        crate::commands::kb::spawn_background_embedding_reindex_if_needed(&app);
    }
    join_res
}

#[tauri::command]
pub async fn models_install_local(
    app: AppHandle,
    state: State<'_, AppState>,
    input: InstallModelInput,
) -> Result<ModelInstallResponse, IpcError> {
    let models_dir = state.paths.models_dir.clone();
    let db = state.db.clone();
    let scheduler = state.scheduler.clone();
    let install_lock = Arc::clone(&state.model_install_lock);
    let cancel_flag = begin_install_cancel_flag(&state);
    let settings = db.get_settings()?;
    let target = input.target;
    let target_key = match target {
        ModelInstallTarget::WhisperBase => "whisperBase",
        ModelInstallTarget::WhisperSmall => "whisperSmall",
        ModelInstallTarget::OllamaRecommended => "ollamaRecommended",
    };

    let worker_app = app.clone();
    let worker_cancel = Arc::clone(&cancel_flag);
    let join_res: Result<ModelInstallResponse, IpcError> =
        tauri::async_runtime::spawn_blocking(move || {
            let _guard = install_lock.lock().unwrap_or_else(|e| e.into_inner());
            if worker_cancel.load(Ordering::Acquire) {
                return Err(cancelled_error());
            }
            match target {
                ModelInstallTarget::WhisperBase => {
                    ensure_whisper_binary(&worker_app, target_key)?;
                    let path = download_model_file(
                        &worker_app,
                        target_key,
                        &models_dir,
                        "ggml-base.bin",
                        "Whisper Base",
                        WHISPER_BASE_URL,
                        WHISPER_BASE_BYTES,
                        MIN_VALID_WHISPER_BYTES,
                        None,
                        &worker_cancel,
                    )?;
                    let latest_settings = db.get_settings()?;
                    emit_models_status(
                        &worker_app,
                        build_status_from_parts(&models_dir, &scheduler, &latest_settings),
                    );
                    Ok(ModelInstallResponse {
                        installed: true,
                        target: target_key.to_owned(),
                        message: "Whisper Base is ready for local transcription.".to_owned(),
                        installed_path: Some(path.to_string_lossy().into_owned()),
                    })
                }
                ModelInstallTarget::WhisperSmall => {
                    ensure_whisper_binary(&worker_app, target_key)?;
                    let path = download_model_file(
                        &worker_app,
                        target_key,
                        &models_dir,
                        "ggml-small.bin",
                        "Whisper Small",
                        WHISPER_SMALL_URL,
                        WHISPER_SMALL_BYTES,
                        MIN_VALID_WHISPER_BYTES,
                        None,
                        &worker_cancel,
                    )?;
                    let latest_settings = db.get_settings()?;
                    emit_models_status(
                        &worker_app,
                        build_status_from_parts(&models_dir, &scheduler, &latest_settings),
                    );
                    Ok(ModelInstallResponse {
                        installed: true,
                        target: target_key.to_owned(),
                        message: "Whisper Small is ready for local transcription.".to_owned(),
                        installed_path: Some(path.to_string_lossy().into_owned()),
                    })
                }
                ModelInstallTarget::OllamaRecommended => {
                    let msg = pull_ollama_models(&worker_app, target_key, settings.active_profile)?;
                    let mut next = db.get_settings()?;
                    next.loopback_endpoint = Some("http://127.0.0.1:11434".to_owned());
                    let updated = db.update_settings(&next)?;
                    emit_models_status(
                        &worker_app,
                        build_status_from_parts(&models_dir, &scheduler, &updated),
                    );
                    Ok(ModelInstallResponse {
                        installed: true,
                        target: target_key.to_owned(),
                        message: msg,
                        installed_path: None,
                    })
                }
            }
        })
        .await
        .map_err(|err| IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Model installation task failed: {err}"),
            retryable: true,
        })?;

    clear_install_cancel_flag(&state, &cancel_flag);
    emit_install_outcome(&app, target_key, &join_res);
    if join_res.is_ok() && target == ModelInstallTarget::OllamaRecommended {
        crate::commands::kb::spawn_background_embedding_reindex_if_needed(&app);
    }
    join_res
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(tag: &str) -> Self {
            let unique = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "khairn-models-test-{tag}-{}-{unique}",
                std::process::id()
            ));
            assert!(std::fs::create_dir_all(&dir).is_ok());
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write_sized_file(path: &Path, size: usize) {
        let content = vec![0u8; size];
        assert!(std::fs::write(path, content).is_ok());
    }

    #[test]
    fn given_option_a_packs_when_computed_then_lite_balanced_need_no_whisper_bin() {
        let dir = TestDir::new("packs");
        let lite_spec = pack_spec(HardwareProfile::Lite);
        let balanced_spec = pack_spec(HardwareProfile::Balanced);
        let pro_spec = pack_spec(HardwareProfile::Pro);

        // Install all 3 tinyasr files + Lite LLM + shared embedding (no whisper-cli!).
        for comp in TINYASR_COMPONENTS {
            let Ok(file) = std::fs::File::create(dir.path().join(comp.filename)) else {
                panic!("create tinyasr file failed");
            };
            assert!(file.set_len(comp.min_uncompressed_bytes).is_ok());
        }
        for (name, len) in [
            (lite_spec.llm_filename, MIN_VALID_GGUF_BYTES),
            (lite_spec.embedding_filename, MIN_VALID_GGUF_BYTES),
            (SPEAKER_MODEL_FILENAME, MIN_VALID_SPEAKER_MODEL_BYTES),
        ] {
            let Ok(file) = std::fs::File::create(dir.path().join(name)) else {
                panic!("create model file failed");
            };
            assert!(file.set_len(len).is_ok());
        }

        let packs = compute_profile_packs(dir.path(), false, true, true);
        assert!(packs[0].stt_installed);
        assert!(packs[0].llm_installed);
        assert!(packs[0].embedding_installed);
        assert!(packs[0].diarizer_installed);
        assert!(packs[0].fully_installed);
        assert_eq!(packs[0].total_size_mb, 1604);
        assert_eq!(packs[0].missing_size_mb, 0);
        assert!(packs[1].stt_installed);
        assert_eq!(packs[1].total_size_mb, 2995);
        assert_eq!(packs[2].total_size_mb, 5972);
        assert!(!packs[2].stt_installed);

        // Pro still requires whisper-cli + ggml-large-v3-turbo-q8_0.bin.
        if let SttPackKind::WhisperFile { filename, .. } = pro_spec.stt {
            let Ok(wf) = std::fs::File::create(dir.path().join(filename)) else {
                panic!("create pro whisper failed");
            };
            assert!(wf.set_len(MIN_VALID_WHISPER_BYTES).is_ok());
        }
        let no_whisper_bin = compute_profile_packs(dir.path(), false, true, true);
        assert!(!no_whisper_bin[2].stt_installed);
        let with_whisper_bin = compute_profile_packs(dir.path(), true, true, true);
        assert!(with_whisper_bin[2].stt_installed);

        // Balanced with LLM + embedding installed and missing tinyasr reports 38 MB missing.
        let upgrade_dir = TestDir::new("upgrade");
        for name in [balanced_spec.llm_filename, balanced_spec.embedding_filename] {
            let Ok(file) = std::fs::File::create(upgrade_dir.path().join(name)) else {
                panic!("create balanced gguf failed");
            };
            assert!(file.set_len(MIN_VALID_GGUF_BYTES).is_ok());
        }
        let up_packs = compute_profile_packs(upgrade_dir.path(), true, true, true);
        assert!(!up_packs[1].stt_installed);
        assert!(up_packs[1].llm_installed);
        assert!(up_packs[1].embedding_installed);
        assert_eq!(
            up_packs[1].missing_size_mb,
            TINYASR_TOTAL_SIZE_MB + SPEAKER_MODEL_SIZE_MB
        );

        // Partial .en-ru-uk.tzf.gz.part reduces missing_size_mb.
        let part_path = upgrade_dir
            .path()
            .join(format!(".{TINYASR_MODEL_FILENAME}.gz.part"));
        write_sized_file(&part_path, 10 * 1024 * 1024);
        let up_with_part = compute_profile_packs(upgrade_dir.path(), true, true, true);
        assert_eq!(
            up_with_part[1].missing_size_mb,
            TINYASR_TOTAL_SIZE_MB + SPEAKER_MODEL_SIZE_MB - 10
        );
    }

    #[test]
    fn given_gzip_file_when_decompressed_then_verifies_min_size_and_cleans_tmp() {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;

        let dir = TestDir::new("gzip");
        let gz_path = dir.path().join("sample.tzf.gz");
        let dest_path = dir.path().join("sample.tzf");
        let payload = vec![42u8; 4096];

        let Ok(file) = std::fs::File::create(&gz_path) else {
            panic!("create gz failed");
        };
        let mut encoder = GzEncoder::new(file, Compression::default());
        assert!(encoder.write_all(&payload).is_ok());
        assert!(encoder.finish().is_ok());

        let Ok(len) = decompress_gzip_file_atomically(&gz_path, &dest_path, 2048) else {
            panic!("decompress failed");
        };
        assert_eq!(len, 4096);
        assert!(dest_path.is_file());
        assert!(!dir.path().join(".sample.tzf.tmp").exists());

        let bad_dest = dir.path().join("short.tzf");
        let short_res = decompress_gzip_file_atomically(&gz_path, &bad_dest, 10_000);
        assert!(short_res.is_err());
        assert!(!bad_dest.exists());
        assert!(!dir.path().join(".short.tzf.tmp").exists());
    }

    #[test]
    fn given_nist_fips_180_4_vectors_when_hashed_then_matches_exact_sha256_digests() {
        let hash = |bytes: &[u8]| {
            let mut h = Sha256Hasher::new();
            h.update(bytes);
            h.finalize_hex()
        };
        assert_eq!(
            hash(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hash(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hash(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn given_downloaded_part_when_sha256_mismatches_then_deletes_part_and_errors() {
        let dir = TestDir::new("sha256-check");
        let part = dir.path().join(".model.onnx.part");
        assert!(std::fs::write(&part, b"abc").is_ok());

        let ok = verify_downloaded_file_integrity(
            &part,
            3,
            1,
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        );
        assert_eq!(ok.ok(), Some(3));
        assert!(part.exists());

        let bad_digest = verify_downloaded_file_integrity(&part, 3, 1, Some(&"0".repeat(64)));
        assert!(bad_digest.is_err());
        assert!(!part.exists());
    }
}
