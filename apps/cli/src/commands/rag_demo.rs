use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use khairn_domain::{QaScope, UserSettings};
use khairn_inference::{
    resolve_embedding_engine_with_models_dir, resolve_llm_engine_with_models_dir,
};
use khairn_rag::{answer_question_grounded, index_local_source, QaRequest};
use khairn_storage::{KhairnPaths, StorageDb};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

pub fn run(path: &str, question: &str, models_dir_override: Option<&str>) -> Result<()> {
    let models_dir = match models_dir_override {
        Some(raw) if !raw.trim().is_empty() => PathBuf::from(raw),
        _ => KhairnPaths::resolve()?.models_dir,
    };
    let settings = UserSettings::default();
    let db = StorageDb::open_in_memory()?;
    let embedder = resolve_embedding_engine_with_models_dir(&settings, &models_dir, None)?;
    let llm = resolve_llm_engine_with_models_dir(&settings, &models_dir, None)?;

    let (source, progress) = index_local_source(
        &db,
        embedder.as_ref(),
        Path::new(path),
        None,
        now_ms(),
        |_| {},
    )?;

    let answer = answer_question_grounded(
        &QaRequest {
            request_id: "cli-rag-demo".to_owned(),
            meeting_id: None,
            question: question.to_owned(),
            scope: QaScope::KnowledgeBase,
        },
        &[],
        &db,
        embedder.as_ref(),
        llm.as_ref(),
        || false,
    )?;

    let payload = serde_json::json!({
        "embeddingModelId": embedder.model_id(),
        "embeddingDim": embedder.dimension(),
        "llmModelId": llm.model_id(),
        "source": source,
        "indexProgress": progress,
        "qaAnswer": answer,
    });
    println!("{}", serde_json::to_string_pretty(&payload)?);
    Ok(())
}
