use serde::{Deserialize, Serialize};

/// OS audio stream metadata for a single active client process (zero PCM capture).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveAudioClient {
    pub pid: Option<u32>,
    pub bundle_or_app_id: String,
    pub process_name: String,
    pub media_name: Option<String>,
    pub is_input_active: bool,
    pub is_output_active: bool,
}

/// Port for inspecting OS audio stream metadata without capturing raw microphone audio.
pub trait CallDetectorPort: Send + Sync {
    fn active_clients(&self) -> Vec<ActiveAudioClient>;
}
