use serde::{Deserialize, Serialize};

use crate::errors::InferenceError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InferencePriority {
    P0Realtime = 0,
    P1Interactive = 1,
    P2Notes = 2,
    P3Ambient = 3,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmRequest {
    pub priority: InferencePriority,
    pub system_prompt: String,
    pub user_prompt: String,
    pub shorthand_anchor: Option<String>,
    pub max_tokens: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmResponse {
    pub text: String,
    pub model_id: String,
}

pub trait LlmEngine: Send + Sync {
    fn model_id(&self) -> &str;
    fn generate(&self, request: &LlmRequest) -> Result<LlmResponse, InferenceError>;
}

pub trait EmbeddingEngine: Send + Sync {
    fn model_id(&self) -> &str;
    fn dimension(&self) -> usize;
    fn embed(&self, text: &str) -> Result<Vec<f32>, InferenceError>;
}
