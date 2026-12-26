use serde::Serialize;
use khairn_domain::{InferenceError, NotesError, StorageError};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

impl From<StorageError> for IpcError {
    fn from(err: StorageError) -> Self {
        let code = match err {
            StorageError::NotFound(_) => "NOT_FOUND",
            StorageError::Database(_) | StorageError::Io(_) => "STORAGE_IO_ERROR",
        };
        Self {
            code: code.to_owned(),
            message: err.to_string(),
            retryable: false,
        }
    }
}

impl From<InferenceError> for IpcError {
    fn from(err: InferenceError) -> Self {
        let code = match err {
            InferenceError::NonLoopbackEndpointRejected(_) => "NON_LOOPBACK_ENDPOINT_REJECTED",
            InferenceError::InvalidEndpoint(_) => "VALIDATION_ERROR",
            InferenceError::Cancelled => "INFERENCE_BUSY",
            InferenceError::ModelNotInstalled(_) => "MODEL_NOT_INSTALLED",
            InferenceError::Failed(_) => "INFERENCE_BUSY",
        };
        Self {
            code: code.to_owned(),
            message: err.to_string(),
            retryable: matches!(err, InferenceError::Cancelled | InferenceError::Failed(_)),
        }
    }
}

impl From<NotesError> for IpcError {
    fn from(err: NotesError) -> Self {
        Self {
            code: "VALIDATION_ERROR".to_owned(),
            message: err.to_string(),
            retryable: false,
        }
    }
}
