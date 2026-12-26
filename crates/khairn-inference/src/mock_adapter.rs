use khairn_domain::{EmbeddingEngine, InferenceError, LlmEngine, LlmRequest, LlmResponse};

const MOCK_LLM_MODEL_ID: &str = "mock-gemma-4-local";
const MOCK_EMBEDDING_MODEL_ID: &str = "mock-embedding-gemma-2";
const MOCK_EMBEDDING_DIM: usize = 384;

/// Deterministic offline LLM used in unit/integration tests and Phase 1 replay flows.
#[derive(Debug, Default, Clone)]
pub struct MockLlmEngine;

impl MockLlmEngine {
    pub fn new() -> Self {
        Self
    }
}

impl LlmEngine for MockLlmEngine {
    fn model_id(&self) -> &str {
        MOCK_LLM_MODEL_ID
    }

    #[tracing::instrument(skip(self, request), fields(model = MOCK_LLM_MODEL_ID, prompt_chars = request.user_prompt.len()))]
    fn generate(&self, request: &LlmRequest) -> Result<LlmResponse, InferenceError> {
        let context_snippet = request
            .user_prompt
            .lines()
            .filter_map(|line| line.strip_prefix("- "))
            .next()
            .unwrap_or("no transcript context available");

        let expanded = match &request.shorthand_anchor {
            Some(anchor) => format!(
                "{} — context from call: {}",
                anchor.trim(),
                context_snippet.trim()
            ),
            None => format!("Summary grounded locally: {}", context_snippet.trim()),
        };

        Ok(LlmResponse {
            text: expanded,
            model_id: MOCK_LLM_MODEL_ID.to_owned(),
        })
    }
}

fn hash_feature_into(vec: &mut [f32], feature: &[u8], weight: f32) {
    let digest = blake3::hash(feature);
    let bytes = digest.as_bytes();
    let idx_raw = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    let idx = idx_raw % vec.len();
    let sign = if (bytes[4] & 1) == 0 {
        1.0_f32
    } else {
        -1.0_f32
    };
    if let Some(slot) = vec.get_mut(idx) {
        *slot += sign * weight;
    }
}

/// Deterministic offline embedding model producing normalized 384-d vectors via
/// token and character-trigram feature hashing so semantically related local text
/// shares positive cosine similarity without any external model weights.
#[derive(Debug, Default, Clone)]
pub struct MockEmbeddingEngine;

impl MockEmbeddingEngine {
    pub fn new() -> Self {
        Self
    }
}

impl EmbeddingEngine for MockEmbeddingEngine {
    fn model_id(&self) -> &str {
        MOCK_EMBEDDING_MODEL_ID
    }

    fn dimension(&self) -> usize {
        MOCK_EMBEDDING_DIM
    }

    #[tracing::instrument(skip(self, text), fields(model = MOCK_EMBEDDING_MODEL_ID, chars = text.len()))]
    fn embed(&self, text: &str) -> Result<Vec<f32>, InferenceError> {
        let mut out = vec![0.0_f32; MOCK_EMBEDDING_DIM];
        let mut feature_count = 0usize;

        for token in text
            .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
            .filter(|t| !t.is_empty())
        {
            let lower = token.to_lowercase();
            hash_feature_into(&mut out, format!("tok:{lower}").as_bytes(), 2.0);
            feature_count += 1;

            let chars: Vec<char> = lower.chars().collect();
            if chars.len() >= 3 {
                for window in chars.windows(3) {
                    let gram: String = window.iter().collect();
                    hash_feature_into(&mut out, format!("g3:{gram}").as_bytes(), 0.6);
                    feature_count += 1;
                }
            }
        }

        if feature_count == 0 {
            let mut hasher = blake3::Hasher::new();
            hasher.update(b"");
            let mut reader = hasher.finalize_xof();
            let mut buf = [0u8; MOCK_EMBEDDING_DIM];
            reader.fill(&mut buf);
            for (slot, byte) in out.iter_mut().zip(buf) {
                *slot = (f32::from(byte) / 127.5) - 1.0;
            }
        }

        let norm_sq: f32 = out.iter().map(|v| v * v).sum();
        let norm = norm_sq.sqrt().max(f32::EPSILON);
        for val in &mut out {
            *val /= norm;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use khairn_domain::InferencePriority;

    use super::*;

    #[test]
    fn given_shorthand_and_transcript_when_mock_llm_generates_then_preserves_anchor() {
        let engine = MockLlmEngine::new();
        let response = engine.generate(&LlmRequest {
            priority: InferencePriority::P2Notes,
            system_prompt: "Expand shorthand".to_owned(),
            user_prompt: "- Launch shifted to June 15".to_owned(),
            shorthand_anchor: Some("launch date".to_owned()),
            max_tokens: 128,
        });
        assert!(response.is_ok());
        if let Ok(res) = response {
            assert!(res.text.starts_with("launch date"));
            assert!(res.text.contains("June 15"));
        }
    }

    #[test]
    fn given_same_text_when_embedded_twice_then_returns_identical_unit_vector() {
        let embedder = MockEmbeddingEngine::new();
        let first = embedder.embed("khairn offline notes");
        let second = embedder.embed("khairn offline notes");
        assert_eq!(first, second);
        if let Ok(vec) = first {
            assert_eq!(vec.len(), MOCK_EMBEDDING_DIM);
            let mag: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
            assert!((mag - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn given_related_and_unrelated_texts_when_embedded_then_cosine_separates_them() {
        let embedder = MockEmbeddingEngine::new();
        let Ok(doc) = embedder.embed("enterprise SLA 99.9 uptime") else {
            panic!("embed failed");
        };
        let Ok(related) = embedder.embed("What is the enterprise SLA uptime target?") else {
            panic!("embed failed");
        };
        let Ok(unrelated) = embedder.embed("garden tomato watering schedule") else {
            panic!("embed failed");
        };
        let dot =
            |a: &[f32], b: &[f32]| -> f32 { a.iter().zip(b.iter()).map(|(x, y)| x * y).sum() };
        assert!(dot(&doc, &related) > 0.35);
        assert!(dot(&doc, &unrelated) < 0.20);
    }
}
