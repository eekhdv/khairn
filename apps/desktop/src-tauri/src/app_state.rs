use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use khairn_domain::MeetingId;
use khairn_inference::{InferenceScheduler, MockLlmEngine};
use khairn_storage::{KhairnPaths, StorageDb};
use khairn_stt::MockSttEngine;

pub struct ActiveRecordingSession {
    pub meeting_id: MeetingId,
    pub stop_flag: Arc<AtomicBool>,
    pub join_handle: Option<JoinHandle<()>>,
}

pub struct AppState {
    pub db: StorageDb,
    pub paths: KhairnPaths,
    pub scheduler: InferenceScheduler,
    pub stt: MockSttEngine,
    pub llm: MockLlmEngine,
    pub qa_cancellations: Mutex<HashMap<String, Arc<AtomicBool>>>,
    pub active_recording: Mutex<Option<ActiveRecordingSession>>,
    pub model_install_cancel: Mutex<Option<Arc<AtomicBool>>>,
    pub model_install_lock: Arc<Mutex<()>>,
}

impl AppState {
    pub fn bootstrap() -> Result<Self, String> {
        let paths = KhairnPaths::resolve().map_err(|e| e.to_string())?;
        paths.ensure_dirs().map_err(|e| e.to_string())?;
        let db = StorageDb::open_file_with_recordings_dir(&paths.db_path, &paths.recordings_dir)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            db,
            paths,
            scheduler: InferenceScheduler::new(),
            stt: MockSttEngine::new(),
            llm: MockLlmEngine::new(),
            qa_cancellations: Mutex::new(HashMap::new()),
            active_recording: Mutex::new(None),
            model_install_cancel: Mutex::new(None),
            model_install_lock: Arc::new(Mutex::new(())),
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

    pub fn stop_active_recording(&self, only_if_matching: Option<&MeetingId>) {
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
            sess.stop_flag.store(true, Ordering::Release);
            if let Some(handle) = sess.join_handle.take() {
                let _ = handle.join();
            }
        }
    }
}
