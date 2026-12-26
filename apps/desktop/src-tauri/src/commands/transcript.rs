use khairn_domain::{MeetingId, MeetingRepository, TranscriptSegment};
use serde::Deserialize;
use tauri::State;

use crate::app_state::AppState;
use crate::ipc_error::IpcError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptListInput {
    pub meeting_id: String,
}

#[tauri::command]
pub fn transcript_list(
    state: State<'_, AppState>,
    input: TranscriptListInput,
) -> Result<Vec<TranscriptSegment>, IpcError> {
    let id = MeetingId::try_from_str(&input.meeting_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    Ok(state.db.list_segments(&id)?)
}
