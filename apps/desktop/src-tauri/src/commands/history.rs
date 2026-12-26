use khairn_domain::{MeetingRepository, MeetingSearchHit};
use serde::Deserialize;
use tauri::State;

use crate::app_state::AppState;
use crate::ipc_error::IpcError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorySearchInput {
    pub query: String,
    pub limit: Option<usize>,
}

#[tauri::command]
pub fn history_search(
    state: State<'_, AppState>,
    input: HistorySearchInput,
) -> Result<Vec<MeetingSearchHit>, IpcError> {
    Ok(state
        .db
        .search_history(&input.query, input.limit.unwrap_or(20))?)
}
