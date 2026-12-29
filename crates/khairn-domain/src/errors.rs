use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("{0} must not be empty or whitespace")]
    EmptyIdentifier(&'static str),
    #[error("validation failed: {0}")]
    Validation(String),
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AudioError {
    #[error("audio device unavailable: {0}")]
    DeviceUnavailable(String),
    #[error("audio permission denied: {0}")]
    PermissionDenied(String),
    #[error("invalid replay fixture: {0}")]
    InvalidFixture(String),
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SttError {
    #[error("stt engine unavailable: {0}")]
    Unavailable(String),
    #[error("transcription failed: {0}")]
    Failed(String),
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum InferenceError {
    #[error("non-loopback inference endpoint rejected by zero-cloud policy: {0}")]
    NonLoopbackEndpointRejected(String),
    #[error("invalid endpoint URL: {0}")]
    InvalidEndpoint(String),
    #[error("inference job cancelled by higher-priority request")]
    Cancelled,
    #[error("model not installed: {0}")]
    ModelNotInstalled(String),
    #[error("embedding dimension mismatch: expected {expected}d, got {actual}d")]
    DimensionMismatch { expected: usize, actual: usize },
    #[error("inference failed: {0}")]
    Failed(String),
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum NotesError {
    #[error("ungrounded citation reference: {0}")]
    UngroundedCitation(String),
    #[error("synthesis failed: {0}")]
    SynthesisFailed(String),
    #[error("validation failed: {0}")]
    Validation(String),
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum RagError {
    #[error("source parse failed: {0}")]
    ParseFailed(String),
    #[error("indexing failed: {0}")]
    IndexFailed(String),
    #[error("ungrounded citation reference: {0}")]
    UngroundedCitation(String),
    #[error(
        "embedding index mismatch: index built with {found_model} ({found_dim}d), active embedder is {expected_model} ({expected_dim}d)"
    )]
    EmbeddingDimensionMismatch {
        expected_model: String,
        expected_dim: usize,
        found_model: String,
        found_dim: usize,
    },
    #[error("rag request cancelled")]
    Cancelled,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum StorageError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("database error: {0}")]
    Database(String),
    #[error("filesystem error: {0}")]
    Io(String),
}
