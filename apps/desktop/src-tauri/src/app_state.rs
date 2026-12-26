use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use khairn_inference::{InferenceScheduler, MockLlmEngine};
use khairn_storage::{KhairnPaths, StorageDb};
use khairn_stt::MockSttEngine;

pub struct AppState {
    pub db: StorageDb,
    pub paths: KhairnPaths,
    pub scheduler: InferenceScheduler,
    pub stt: MockSttEngine,
    pub llm: MockLlmEngine,
    pub qa_cancellations: Mutex<HashMap<String, Arc<AtomicBool>>>,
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
        })
    }
}
