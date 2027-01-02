use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use khairn_audio::MicLevelProbeHandle;
use khairn_domain::{MeetingId, RecordingTrigger, SettingsRepository};
use khairn_inference::{InferenceScheduler, MockLlmEngine};
use khairn_storage::{KhairnPaths, StorageDb};
use khairn_stt::MockSttEngine;

use crate::auto_record::AutoRecordStateMachine;

pub struct ActiveEmbeddingReindex {
    pub model_id: String,
    pub dimension: usize,
    pub cancel: Arc<AtomicBool>,
}

pub enum RecordingControl {
    Pause(Sender<Result<i64, String>>),
    Resume(Sender<Result<i64, String>>),
}

pub struct ActiveRecordingSession {
    pub meeting_id: MeetingId,
    pub stop_flag: Arc<AtomicBool>,
    pub is_paused: Arc<AtomicBool>,
    pub active_elapsed_ms: Arc<AtomicI64>,
    pub pause_cmd_tx: Sender<RecordingControl>,
    pub summarize_on_finish: Arc<AtomicBool>,
    pub audio_stopped_rx: Option<Receiver<()>>,
    pub staged_audio_path: Option<PathBuf>,
    pub trigger_source: RecordingTrigger,
    pub detected_app: Option<String>,
}

pub struct StoppedSessionInfo {
    pub meeting_id: MeetingId,
    pub staged_audio_path: Option<PathBuf>,
    pub trigger_source: RecordingTrigger,
    pub detected_app: Option<String>,
    pub active_elapsed_ms: i64,
}

pub struct AppState {
    pub db: StorageDb,
    pub paths: KhairnPaths,
    pub scheduler: InferenceScheduler,
    pub stt: MockSttEngine,
    pub llm: MockLlmEngine,
    pub qa_cancellations: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub active_recording: Mutex<Option<ActiveRecordingSession>>,
    pub auto_record: Arc<Mutex<AutoRecordStateMachine>>,
    pub active_mic_meter: Mutex<Option<MicLevelProbeHandle>>,
    pub is_quitting: AtomicBool,
    pub summarizing_meetings: Arc<Mutex<HashSet<MeetingId>>>,
    pub queued_markdown_exports: Arc<Mutex<HashSet<MeetingId>>>,
    pub model_install_cancel: Mutex<Option<Arc<AtomicBool>>>,
    pub model_install_lock: Arc<Mutex<()>>,
    pub embedding_reindex_active: Mutex<Option<ActiveEmbeddingReindex>>,
    pub embedding_reindex_lock: Arc<Mutex<()>>,
    pub macos_calendar_permission: Mutex<Option<String>>,
}

impl AppState {
    pub fn bootstrap() -> Result<Self, String> {
        let paths = KhairnPaths::resolve().map_err(|e| e.to_string())?;
        paths.ensure_dirs().map_err(|e| e.to_string())?;
        let cleaned = paths.cleanup_staging_orphans();
        if cleaned > 0 {
            tracing::info!("cleaned {cleaned} orphaned staged recording files on startup");
        }
        let db = StorageDb::open_file_with_recordings_dir(&paths.db_path, &paths.recordings_dir)
            .map_err(|e| e.to_string())?;
        let settings = db.get_settings().unwrap_or_default();
        Ok(Self {
            db,
            paths,
            scheduler: InferenceScheduler::new(),
            stt: MockSttEngine::new(),
            llm: MockLlmEngine::new(),
            qa_cancellations: Mutex::new(HashMap::new()),
            active_recording: Mutex::new(None),
            auto_record: Arc::new(Mutex::new(AutoRecordStateMachine::new(&settings))),
            active_mic_meter: Mutex::new(None),
            is_quitting: AtomicBool::new(false),
            summarizing_meetings: Arc::new(Mutex::new(HashSet::new())),
            queued_markdown_exports: Arc::new(Mutex::new(HashSet::new())),
            model_install_cancel: Mutex::new(None),
            model_install_lock: Arc::new(Mutex::new(())),
            embedding_reindex_active: Mutex::new(None),
            embedding_reindex_lock: Arc::new(Mutex::new(())),
            macos_calendar_permission: Mutex::new(None),
        })
    }

    pub fn cancel_active_model_install(&self) -> bool {
        if let Ok(guard) = self.model_install_cancel.lock() {
            if let Some(ref flag) = *guard {
                flag.store(true, Ordering::Release);
                return true;
            }
        }
        false
    }

    pub fn cancel_active_embedding_reindex(&self) -> bool {
        if let Ok(guard) = self.embedding_reindex_active.lock() {
            if let Some(ref active) = *guard {
                active.cancel.store(true, Ordering::Release);
                return true;
            }
        }
        false
    }

    pub fn stop_mic_meter(&self) {
        if let Ok(mut guard) = self.active_mic_meter.lock() {
            if let Some(mut handle) = guard.take() {
                handle.stop();
            }
        }
    }

    /// Stops active OS audio capture immediately without blocking on tail STT or LLM work.
    pub fn stop_active_recording(
        &self,
        only_if_matching: Option<&MeetingId>,
        trigger_summary: bool,
    ) -> Option<StoppedSessionInfo> {
        let session = match self.active_recording.lock() {
            Ok(mut guard) => match guard.as_ref() {
                Some(active) => {
                    if let Some(expected) = only_if_matching {
                        if &active.meeting_id != expected {
                            None
                        } else {
                            guard.take()
                        }
                    } else {
                        guard.take()
                    }
                }
                None => None,
            },
            Err(_) => None,
        };

        if let Some(mut sess) = session {
            sess.summarize_on_finish
                .store(trigger_summary, Ordering::Release);
            sess.stop_flag.store(true, Ordering::Release);
            if let Some(rx) = sess.audio_stopped_rx.take() {
                let _ = rx.recv_timeout(Duration::from_millis(300));
            }
            return Some(StoppedSessionInfo {
                meeting_id: sess.meeting_id,
                staged_audio_path: sess.staged_audio_path,
                trigger_source: sess.trigger_source,
                detected_app: sess.detected_app,
                active_elapsed_ms: sess.active_elapsed_ms.load(Ordering::Acquire),
            });
        }
        None
    }
}
