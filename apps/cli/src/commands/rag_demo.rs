use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;
use khairn_domain::QaScope;
use khairn_inference::{MockEmbeddingEngine, MockLlmEngine};
use khairn_rag::{answer_question_grounded, index_local_source, QaRequest};
use khairn_storage::StorageDb;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

pub fn run(path: &str, question: &str) -> Result<()> {
    let db = StorageDb::open_in_memory()?;
    let embedder = MockEmbeddingEngine::new();
    let llm = MockLlmEngine::new();

    let (source, progress) =
        index_local_source(&db, &embedder, Path::new(path), None, now_ms(), |_| {})?;

    let answer = answer_question_grounded(
        &QaRequest {
            request_id: "cli-rag-demo".to_owned(),
            meeting_id: None,
            question: question.to_owned(),
            scope: QaScope::KnowledgeBase,
        },
        &[],
        &db,
        &embedder,
        &llm,
        || false,
    )?;

    let payload = serde_json::json!({
        "source": source,
        "indexProgress": progress,
        "qaAnswer": answer,
    });
    println!("{}", serde_json::to_string_pretty(&payload)?);
    Ok(())
}
