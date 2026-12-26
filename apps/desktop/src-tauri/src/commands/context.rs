use khairn_domain::{CardId, ContextCard, ContextCardRepository, MeetingId};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::app_state::AppState;
use crate::ipc_error::IpcError;

fn parse_card_id(raw: &str) -> Result<CardId, IpcError> {
    CardId::try_from_str(raw).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListCardsInput {
    pub meeting_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DismissCardInput {
    pub card_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinCardInput {
    pub card_id: String,
    pub pinned: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DismissedCardResponse {
    pub dismissed: bool,
}

#[tauri::command]
pub fn context_list_cards(
    state: State<'_, AppState>,
    input: ListCardsInput,
) -> Result<Vec<ContextCard>, IpcError> {
    let meeting_id = MeetingId::try_from_str(&input.meeting_id).map_err(|e| IpcError {
        code: "VALIDATION_ERROR".to_owned(),
        message: e.to_string(),
        retryable: false,
    })?;
    Ok(state.db.list_context_cards(&meeting_id)?)
}

#[tauri::command]
pub fn context_dismiss_card(
    state: State<'_, AppState>,
    input: DismissCardInput,
) -> Result<DismissedCardResponse, IpcError> {
    let card_id = parse_card_id(&input.card_id)?;
    state.db.dismiss_context_card(&card_id)?;
    Ok(DismissedCardResponse { dismissed: true })
}

#[tauri::command]
pub fn context_pin_card(
    state: State<'_, AppState>,
    input: PinCardInput,
) -> Result<ContextCard, IpcError> {
    let card_id = parse_card_id(&input.card_id)?;
    Ok(state.db.pin_context_card(&card_id, input.pinned)?)
}
