use std::collections::HashSet;
use std::path::PathBuf;

use khairn_domain::{
    verify_grounded_citations, CaptureMode, CitationSourceKind, ContextCardRepository,
    EmbeddingEngine, EmbeddingIndexMeta, HardwareProfile, IndexingStatus, KnowledgeStore,
    MeetingRepository, QaScope, RagError, SegmentId, Speaker, TranscriptSegment,
};
use khairn_inference::{
    LlamaCppEmbeddingEngine, MockEmbeddingEngine, MockLlmEngine, DEFAULT_EMBEDDING_GGUF_FILENAME,
};
use khairn_rag::{
    answer_question_grounded, check_embedding_index_meta, index_local_source,
    needs_embedding_reindex, rebuild_embeddings_for_active_model, retrieve_hybrid, ContextCardGate,
    HybridSearchConfig, QaRequest, NOT_FOUND_ANSWER,
};
use khairn_storage::StorageDb;

fn golden_fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("fixtures")
        .join("rag-golden")
}

#[test]
fn given_golden_corpus_when_evaluated_then_meets_recall_precision_and_faithfulness_gates() {
    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let embedder = MockEmbeddingEngine::new();
    let llm = MockLlmEngine::new();
    let fixture_dir = golden_fixture_dir();

    let mut progress_events = 0usize;
    let first_index = index_local_source(
        &db,
        &embedder,
        &fixture_dir,
        Some("Golden Corpus"),
        1_000,
        |_| progress_events += 1,
    );
    let Ok((source, first_prog)) = first_index else {
        panic!("initial golden index failed: {first_index:?}");
    };
    assert_eq!(source.status, IndexingStatus::Indexed);
    assert!(first_prog.total_files >= 4);
    assert!(first_prog.updated_chunks >= 4);
    assert!(progress_events >= first_prog.total_files);

    // Re-indexing unchanged corpus skips chunk writes idempotently.
    let second_index = index_local_source(
        &db,
        &embedder,
        &fixture_dir,
        Some("Golden Corpus"),
        2_000,
        |_| {},
    );
    assert!(matches!(
        second_index,
        Ok((_, ref prog)) if prog.updated_chunks == 0 && prog.pruned_chunks == 0
    ));

    // HTML <script> noise must never be indexed.
    assert!(matches!(
        db.search_chunks_lexical("script_noise_must_be_stripped", 5),
        Ok(ref hits) if hits.is_empty()
    ));

    let valid_chunks: HashSet<String> = db
        .list_chunks_by_source(&source.id)
        .map(|list| list.into_iter().map(|c| c.id.as_str().to_owned()).collect())
        .unwrap_or_default();

    let golden_cases: &[(&str, &str)] = &[
        (
            "What is the enterprise SLA uptime target?",
            "enterprise_sla.html",
        ),
        (
            "Which audio subsystem separates SelfUser and RemoteParticipants?",
            "architecture_brief.md",
        ),
        (
            "When is the Linux Beta Launch Freeze event?",
            "launch_calendar.ics",
        ),
        (
            "Where are stereo WAV recordings stored offline?",
            "release_checklist.txt",
        ),
        (
            "How are meeting transcripts and knowledge embeddings stored?",
            "architecture_brief.md",
        ),
        (
            "Which hardware profiles map to Gemma 4 model tags?",
            "release_checklist.txt",
        ),
    ];

    let mut recall_hits = 0usize;
    let mut precision_sum = 0.0_f64;
    let mut total_citations = 0usize;
    let mut verified_citations = 0usize;

    let cfg = HybridSearchConfig {
        final_limit: 3,
        ..HybridSearchConfig::default()
    };

    for (question, expected_file) in golden_cases {
        let Ok(hits) = retrieve_hybrid(&db, &embedder, question, &cfg) else {
            panic!("hybrid retrieval failed for: {question}");
        };
        let found = hits.iter().any(|h| h.snippet.contains(expected_file));
        if found {
            recall_hits += 1;
        }
        let top1_relevant = hits
            .first()
            .is_some_and(|h| h.snippet.contains(expected_file));
        if top1_relevant {
            precision_sum += 1.0;
        }

        let qa = answer_question_grounded(
            &QaRequest {
                request_id: "eval".to_owned(),
                meeting_id: None,
                question: (*question).to_owned(),
                scope: QaScope::KnowledgeBase,
            },
            &[],
            &db,
            &embedder,
            &llm,
            || false,
        );
        let Ok(ans) = qa else {
            panic!("grounded qa failed for: {question}");
        };
        assert!(ans.grounded, "expected grounded answer for: {question}");
        assert!(!ans.citations.is_empty());
        total_citations += ans.citations.len();
        if verify_grounded_citations(&ans.citations, &HashSet::new(), &valid_chunks).is_ok() {
            verified_citations += ans.citations.len();
        }
        assert!(ans
            .citations
            .iter()
            .all(|c| c.source_kind == CitationSourceKind::KnowledgeChunk));
    }

    let context_recall = (recall_hits as f64) / (golden_cases.len() as f64);
    let context_precision = precision_sum / (golden_cases.len() as f64);
    let faithfulness = (verified_citations as f64) / (total_citations.max(1) as f64);

    assert!(
        context_recall >= 0.85,
        "context_recall {context_recall:.2} < 0.85"
    );
    assert!(
        context_precision >= 0.80,
        "context_precision {context_precision:.2} < 0.80"
    );
    assert!(
        (faithfulness - 1.0).abs() < f64::EPSILON,
        "faithfulness {faithfulness:.2} != 1.0"
    );

    // Negative unanswerable queries must refuse without fabricating answers.
    for unanswerable in [
        "What is the cafeteria pizza topping on Tuesday?",
        "Who won the 1998 alpine skiing championship?",
    ] {
        let qa = answer_question_grounded(
            &QaRequest {
                request_id: "eval-neg".to_owned(),
                meeting_id: None,
                question: unanswerable.to_owned(),
                scope: QaScope::KnowledgeBase,
            },
            &[],
            &db,
            &embedder,
            &llm,
            || false,
        );
        assert!(matches!(
            qa,
            Ok(ref ans)
                if !ans.grounded
                    && ans.citations.is_empty()
                    && ans.answer == NOT_FOUND_ANSWER
        ));
    }
}

#[test]
fn given_modified_file_in_temp_corpus_when_reindexed_then_prunes_removed_paragraph() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("tempdir failed");
    };
    let doc = dir.path().join("notes.md");
    assert!(std::fs::write(&doc, "Alpha invariant.\n\nObsolete zetatoken99 paragraph.").is_ok());

    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let embedder = MockEmbeddingEngine::new();

    assert!(index_local_source(&db, &embedder, dir.path(), Some("Temp"), 10, |_| {}).is_ok());
    assert!(matches!(
        db.search_chunks_lexical("zetatoken99", 5),
        Ok(ref hits) if hits.len() == 1
    ));

    assert!(std::fs::write(&doc, "Alpha invariant.\n\nReplacement fresh paragraph.").is_ok());
    let reindexed = index_local_source(&db, &embedder, dir.path(), Some("Temp"), 20, |_| {});
    assert!(matches!(
        reindexed,
        Ok((_, ref prog)) if prog.updated_chunks == 1 && prog.pruned_chunks == 1
    ));
    assert!(matches!(
        db.search_chunks_lexical("zetatoken99", 5),
        Ok(ref hits) if hits.is_empty()
    ));
}

#[test]
fn given_mismatched_embedding_meta_when_retrieving_then_errors_in_strict_and_falls_back_to_fts5() {
    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let embedder = MockEmbeddingEngine::new();
    let fixture_dir = golden_fixture_dir();
    assert!(
        index_local_source(&db, &embedder, &fixture_dir, Some("Golden Docs"), 1, |_| {}).is_ok()
    );
    let other_meta = EmbeddingIndexMeta {
        embedding_model_id: "legacy-embedder".to_owned(),
        embedding_dim: 768,
        updated_at_ms: 1,
    };
    assert!(db.set_embedding_index_meta(&other_meta).is_ok());

    assert!(matches!(
        check_embedding_index_meta(&db, &embedder),
        Err(RagError::EmbeddingDimensionMismatch { found_dim: 768, .. })
    ));

    let strict_err = retrieve_hybrid(
        &db,
        &embedder,
        "enterprise SLA",
        &HybridSearchConfig {
            strict_embedding_match: true,
            ..HybridSearchConfig::default()
        },
    );
    assert!(matches!(
        strict_err,
        Err(RagError::EmbeddingDimensionMismatch { found_dim: 768, .. })
    ));

    let fallback_hits = retrieve_hybrid(
        &db,
        &embedder,
        "enterprise SLA uptime",
        &HybridSearchConfig::default(),
    );
    assert!(matches!(
        fallback_hits,
        Ok(ref hits) if !hits.is_empty() && hits[0].snippet.contains("enterprise_sla.html")
    ));
}

#[cfg(unix)]
#[test]
fn given_mock_to_llama_embedding_switch_when_rebuilt_then_preserves_fts5_and_grounds_citations() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let Ok(dir) = tempfile::tempdir() else {
        panic!("tempdir failed");
    };
    let model = dir.path().join(DEFAULT_EMBEDDING_GGUF_FILENAME);
    assert!(std::fs::write(&model, b"GGUFstub").is_ok());

    let stub_bin = dir.path().join("llama-embedding");
    let vec_768 = (0..768)
        .map(|i| if i == 0 { "1.0" } else { "0.01" })
        .collect::<Vec<_>>()
        .join(",");
    let script = format!(
        "#!/bin/sh\nprintf '{{\"object\":\"list\",\"data\":[{{\"embedding\":[{vec_768}]}}]}}\\n'\n"
    );
    assert!(std::fs::write(&stub_bin, script).is_ok());
    let mut perms = match std::fs::metadata(&stub_bin) {
        Ok(m) => m.permissions(),
        Err(err) => panic!("metadata failed: {err}"),
    };
    perms.set_mode(0o755);
    assert!(std::fs::set_permissions(&stub_bin, perms).is_ok());

    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let mock_embedder = MockEmbeddingEngine::new();
    let llm = MockLlmEngine::new();
    let fixture_dir = golden_fixture_dir();
    let Ok((source, _)) = index_local_source(
        &db,
        &mock_embedder,
        &fixture_dir,
        Some("Golden"),
        10,
        |_| {},
    ) else {
        panic!("initial mock index failed");
    };
    let initial_chunks = db.list_chunks_by_source(&source.id).unwrap_or_default();
    assert!(!initial_chunks.is_empty());

    let Ok(llama_embedder) =
        LlamaCppEmbeddingEngine::new(stub_bin, model, HardwareProfile::Lite, 768)
    else {
        panic!("llama embedder init failed");
    };

    assert_eq!(needs_embedding_reindex(&db, &llama_embedder), Ok(true));

    // Before rebuild completes, lexical FTS5 Q&A remains responsive and grounded.
    let pre_qa = answer_question_grounded(
        &QaRequest {
            request_id: "pre-rebuild".to_owned(),
            meeting_id: None,
            question: "What is the enterprise SLA uptime target?".to_owned(),
            scope: QaScope::KnowledgeBase,
        },
        &[],
        &db,
        &llama_embedder,
        &llm,
        || false,
    );
    assert!(matches!(pre_qa, Ok(ref ans) if ans.grounded && !ans.citations.is_empty()));

    // Abort mid-rebuild after 1 chunk; metadata stays old and remaining chunks resume cleanly.
    let checks = AtomicUsize::new(0);
    let partial = rebuild_embeddings_for_active_model(
        &db,
        &llama_embedder,
        20,
        || checks.fetch_add(1, Ordering::Relaxed) >= 1,
        |_| {},
    );
    assert!(matches!(
        partial,
        Ok(ref report) if !report.completed && report.rebuilt_chunks == 1
    ));
    assert_eq!(needs_embedding_reindex(&db, &llama_embedder), Ok(true));

    let full = rebuild_embeddings_for_active_model(&db, &llama_embedder, 30, || false, |_| {});
    let Ok(report) = full else {
        panic!("full rebuild failed: {full:?}");
    };
    assert!(report.completed);
    assert_eq!(report.dimension, 768);
    assert_eq!(report.rebuilt_chunks, initial_chunks.len() - 1);
    assert_eq!(needs_embedding_reindex(&db, &llama_embedder), Ok(false));

    let after_chunks = db.list_chunks_by_source(&source.id).unwrap_or_default();
    assert_eq!(after_chunks.len(), initial_chunks.len());
    assert!(matches!(
        db.get_embedding_index_meta(),
        Ok(Some(ref meta)) if meta.embedding_model_id == llama_embedder.model_id() && meta.embedding_dim == 768
    ));

    // Context Cards and Live Q&A both return grounded citations with zero Ollama process.
    let Ok(meeting) = db.create_meeting("SLA Sync", CaptureMode::Replay, 100, "lite", None) else {
        panic!("create meeting failed");
    };
    let segs = vec![TranscriptSegment {
        id: SegmentId::new(),
        meeting_id: meeting.id.clone(),
        speaker: Speaker::RemoteParticipants,
        text: "Let us verify the enterprise SLA uptime target and acknowledgement window"
            .to_owned(),
        start_ms: 0,
        end_ms: 4_000,
        is_final: true,
        speaker_id: None,
        speaker_label: None,
    }];
    let mut gate = ContextCardGate::new(60_000, 30_000, 0.45);
    let card = gate.evaluate_window(&meeting.id, &segs, 4_000, &db, &llama_embedder);
    assert!(matches!(card, Ok(Some(ref c)) if !c.citations.is_empty()));

    let post_qa = answer_question_grounded(
        &QaRequest {
            request_id: "post-rebuild".to_owned(),
            meeting_id: None,
            question: "What is the enterprise SLA uptime target?".to_owned(),
            scope: QaScope::KnowledgeBase,
        },
        &[],
        &db,
        &llama_embedder,
        &llm,
        || false,
    );
    assert!(matches!(post_qa, Ok(ref ans) if ans.grounded && !ans.citations.is_empty()));
}

#[test]
fn given_transcript_topic_shift_when_gate_evaluates_then_emits_grounded_card_once_and_persists() {
    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let embedder = MockEmbeddingEngine::new();
    let fixture_dir = golden_fixture_dir();
    assert!(
        index_local_source(&db, &embedder, &fixture_dir, Some("Golden Docs"), 1, |_| {}).is_ok()
    );

    let Ok(meeting) =
        db.create_meeting("Customer Call", CaptureMode::Replay, 100, "balanced", None)
    else {
        panic!("create meeting failed");
    };

    let mut gate = ContextCardGate::new(60_000, 30_000, 0.45);

    // Small talk stays silent.
    let greeting = vec![TranscriptSegment {
        id: SegmentId::new(),
        meeting_id: meeting.id.clone(),
        speaker: Speaker::RemoteParticipants,
        text: "Good morning everyone, thanks for joining".to_owned(),
        start_ms: 0,
        end_ms: 2_000,
        is_final: true,
        speaker_id: None,
        speaker_label: None,
    }];
    assert!(matches!(
        gate.evaluate_window(&meeting.id, &greeting, 2_000, &db, &embedder),
        Ok(None)
    ));

    // Topic shift onto SLA emits grounded card.
    let sla_turn = vec![TranscriptSegment {
        id: SegmentId::new(),
        meeting_id: meeting.id.clone(),
        speaker: Speaker::RemoteParticipants,
        text: "Let us verify the enterprise SLA uptime target and acknowledgement window"
            .to_owned(),
        start_ms: 3_000,
        end_ms: 8_000,
        is_final: true,
        speaker_id: None,
        speaker_label: None,
    }];
    let card_res = gate.evaluate_window(&meeting.id, &sla_turn, 8_000, &db, &embedder);
    let Ok(Some(card)) = card_res else {
        panic!("expected proactive context card for SLA shift: {card_res:?}");
    };
    assert!(!card.citations.is_empty());
    assert!(db.save_context_card(&card).is_ok());

    // Duplicate window within cooldown or with same chunks does not repeat.
    assert!(matches!(
        gate.evaluate_window(&meeting.id, &sla_turn, 10_000, &db, &embedder),
        Ok(None)
    ));
    assert!(matches!(
        gate.evaluate_window(&meeting.id, &sla_turn, 60_000, &db, &embedder),
        Ok(None)
    ));

    let pinned = db.pin_context_card(&card.id, true);
    assert!(matches!(pinned, Ok(ref c) if c.pinned));
    assert!(db.dismiss_context_card(&card.id).is_ok());
    assert!(matches!(
        db.list_context_cards(&meeting.id),
        Ok(ref list) if list.len() == 1 && list[0].pinned && list[0].dismissed
    ));
}
