use std::path::{Path, PathBuf};
use std::process::Command;

use khairn_domain::{
    HardwareProfile, HardwareProfileProbe, InstalledModel, SettingsRepository, UserSettings,
};
use khairn_inference::{
    default_litert_model_filename, default_ollama_model, discover_installed_models, probe_hardware,
    validate_loopback_endpoint, RuntimeStatus,
};
use khairn_stt::discover_whisper_runtime;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::app_state::AppState;
use crate::events::{
    emit_models_install_progress, emit_models_status, ModelInstallProgressPayload,
};
use crate::ipc_error::IpcError;

const WHISPER_BASE_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin";
const WHISPER_SMALL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin";
const MIN_VALID_WHISPER_BYTES: u64 = 1_000_000;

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
        } else {
            "mock-local".to_owned()
        }
    };
    let stt_ready = discover_whisper_runtime(models_dir).is_some();
    let snap = scheduler.snapshot();
    RuntimeStatus {
        active_profile: settings.active_profile,
        active_backend,
        stt_ready,
        llm_ready: true,
        embedder_ready: true,
        scheduler_depth: snap.total,
        scheduler: snap,
    }
}

fn build_status(state: &AppState, settings: &UserSettings) -> RuntimeStatus {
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

fn ensure_whisper_binary(app: &AppHandle, target_key: &str) -> Result<(), IpcError> {
    let existing = find_binary(
        &[
            "/opt/homebrew/bin/whisper-cli",
            "/usr/local/bin/whisper-cli",
            "/usr/bin/whisper-cli",
            "/opt/homebrew/bin/whisper-cpp",
            "/usr/local/bin/whisper-cpp",
        ],
        &["whisper-cli", "whisper-cpp"],
    );
    if existing.is_some() {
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
                message: "whisper.cpp is not installed and Homebrew was not found. Install Homebrew or place whisper-cli in PATH.".to_owned(),
                retryable: false,
            });
        };
        emit_models_install_progress(
            app,
            ModelInstallProgressPayload {
                target: target_key.to_owned(),
                stage: "installingBinary".to_owned(),
                message: "Installing whisper.cpp via Homebrew...".to_owned(),
                error: None,
            },
        );
        let output = Command::new(&brew)
            .args(["install", "whisper-cpp"])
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
                message: format!("Homebrew whisper-cpp install failed: {}", stderr.trim()),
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
            message: "whisper.cpp binary not found. Install whisper-cli from your package manager and retry.".to_owned(),
            retryable: false,
        })
    }
}

fn download_whisper_model(
    app: &AppHandle,
    target_key: &str,
    models_dir: &Path,
    filename: &str,
    url: &str,
) -> Result<PathBuf, IpcError> {
    std::fs::create_dir_all(models_dir).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to create models folder: {err}"),
        retryable: false,
    })?;
    let final_path = models_dir.join(filename);
    let part_path = models_dir.join(format!(".{filename}.part"));

    emit_models_install_progress(
        app,
        ModelInstallProgressPayload {
            target: target_key.to_owned(),
            stage: "downloading".to_owned(),
            message: format!("Downloading {filename}..."),
            error: None,
        },
    );

    let curl =
        find_binary(&["/usr/bin/curl", "/opt/homebrew/bin/curl"], &["curl"]).ok_or_else(|| {
            IpcError {
                code: "MODEL_NOT_INSTALLED".to_owned(),
                message: "curl is required to download local model files.".to_owned(),
                retryable: false,
            }
        })?;

    let output = Command::new(&curl)
        .args(["-fL", "--silent", "--show-error", "-o"])
        .arg(&part_path)
        .arg(url)
        .output()
        .map_err(|err| {
            let _ = std::fs::remove_file(&part_path);
            IpcError {
                code: "STORAGE_IO_ERROR".to_owned(),
                message: format!("Failed to start download: {err}"),
                retryable: true,
            }
        })?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&part_path);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(IpcError {
            code: "MODEL_NOT_INSTALLED".to_owned(),
            message: format!("Download failed: {}", stderr.trim()),
            retryable: true,
        });
    }

    let meta = std::fs::metadata(&part_path).map_err(|err| {
        let _ = std::fs::remove_file(&part_path);
        IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Unable to verify downloaded file: {err}"),
            retryable: true,
        }
    })?;
    if meta.len() < MIN_VALID_WHISPER_BYTES {
        let _ = std::fs::remove_file(&part_path);
        return Err(IpcError {
            code: "MODEL_NOT_INSTALLED".to_owned(),
            message: "Downloaded model file appears incomplete.".to_owned(),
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
            message: "Ollama is not installed yet. Install Ollama from ollama.com, then click Pull again.".to_owned(),
            retryable: false,
        });
    };
    let llm_model = default_ollama_model(profile);
    for model in [llm_model, "embeddinggemma"] {
        emit_models_install_progress(
            app,
            ModelInstallProgressPayload {
                target: target_key.to_owned(),
                stage: "pulling".to_owned(),
                message: format!("Pulling {model} via Ollama..."),
                error: None,
            },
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

fn pick_model_file() -> Result<Option<PathBuf>, IpcError> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("/usr/bin/osascript")
            .args([
                "-e",
                "POSIX path of (choose file with prompt \"Select a local Whisper, GGUF, or LiteRT-LM model file\")",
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

#[tauri::command]
pub fn models_get_hardware_probe() -> HardwareProfileProbe {
    probe_hardware()
}

#[tauri::command]
pub fn models_list(state: State<'_, AppState>) -> Vec<InstalledModel> {
    discover_installed_models(&state.paths.models_dir)
}

#[tauri::command]
pub fn models_get_status(state: State<'_, AppState>) -> Result<RuntimeStatus, IpcError> {
    let settings = state.db.get_settings()?;
    Ok(build_status(&state, &settings))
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
    emit_models_status(&app, build_status(&state, &updated));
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
    emit_models_status(&app, build_status(&state, &updated));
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
    let dest = state.paths.models_dir.join(&filename);
    std::fs::copy(&source_path, &dest).map_err(|err| IpcError {
        code: "STORAGE_IO_ERROR".to_owned(),
        message: format!("Unable to copy model into Khairn models folder: {err}"),
        retryable: false,
    })?;
    let settings = state.db.get_settings()?;
    emit_models_status(&app, build_status(&state, &settings));
    Ok(ImportedModelResponse {
        imported: true,
        filename: Some(filename),
        models: discover_installed_models(&state.paths.models_dir),
    })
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
    let settings = db.get_settings()?;
    let target = input.target;
    let target_key = match target {
        ModelInstallTarget::WhisperBase => "whisperBase",
        ModelInstallTarget::WhisperSmall => "whisperSmall",
        ModelInstallTarget::OllamaRecommended => "ollamaRecommended",
    };

    let worker_app = app.clone();
    let join_res: Result<ModelInstallResponse, IpcError> =
        tauri::async_runtime::spawn_blocking(move || match target {
            ModelInstallTarget::WhisperBase => {
                ensure_whisper_binary(&worker_app, target_key)?;
                let path = download_whisper_model(
                    &worker_app,
                    target_key,
                    &models_dir,
                    "ggml-base.bin",
                    WHISPER_BASE_URL,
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
                let path = download_whisper_model(
                    &worker_app,
                    target_key,
                    &models_dir,
                    "ggml-small.bin",
                    WHISPER_SMALL_URL,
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
        })
        .await
        .map_err(|err| IpcError {
            code: "STORAGE_IO_ERROR".to_owned(),
            message: format!("Model installation task failed: {err}"),
            retryable: true,
        })?;

    match join_res {
        Ok(resp) => {
            emit_models_install_progress(
                &app,
                ModelInstallProgressPayload {
                    target: target_key.to_owned(),
                    stage: "done".to_owned(),
                    message: resp.message.clone(),
                    error: None,
                },
            );
            Ok(resp)
        }
        Err(err) => {
            emit_models_install_progress(
                &app,
                ModelInstallProgressPayload {
                    target: target_key.to_owned(),
                    stage: "error".to_owned(),
                    message: err.message.clone(),
                    error: Some(err.message.clone()),
                },
            );
            Err(err)
        }
    }
}
