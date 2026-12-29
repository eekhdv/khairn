use khairn_domain::{AudioError, InferenceError, NotesError, RagError, StorageError};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

impl From<AudioError> for IpcError {
    fn from(err: AudioError) -> Self {
        let (code, retryable) = match err {
            AudioError::DeviceUnavailable(_) => ("AUDIO_DEVICE_UNAVAILABLE", true),
            AudioError::PermissionDenied(_) => ("AUDIO_PERMISSION_DENIED", false),
            AudioError::InvalidFixture(_) => ("VALIDATION_ERROR", false),
        };
        Self {
            code: code.to_owned(),
            message: err.to_string(),
            retryable,
        }
    }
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
            InferenceError::DimensionMismatch { .. } => "VALIDATION_ERROR",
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

impl From<RagError> for IpcError {
    fn from(err: RagError) -> Self {
        let (code, retryable) = match err {
            RagError::ParseFailed(_) => ("SOURCE_PARSE_FAILED", false),
            RagError::IndexFailed(_) => ("STORAGE_IO_ERROR", true),
            RagError::UngroundedCitation(_) => ("VALIDATION_ERROR", false),
            RagError::EmbeddingDimensionMismatch { .. } => ("VALIDATION_ERROR", false),
            RagError::Cancelled => ("INFERENCE_BUSY", true),
        };
        Self {
            code: code.to_owned(),
            message: err.to_string(),
            retryable,
        }
    }
}
