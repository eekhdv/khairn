use std::path::PathBuf;

use khairn_domain::{
    CaptureMode, ChunkId, DocumentChunk, EmbeddingEngine, HardwareProfile, KnowledgeStore,
    MeetingRepository, Modality, QaScope, SourceId,
};
use khairn_inference::{
    discover_installed_models, recommend_hardware_profile, MockEmbeddingEngine, MockLlmEngine,
};
use khairn_rag::{
    answer_question_grounded, format_chunk_span, index_local_source, retrieve_hybrid,
    HybridSearchConfig, QaRequest,
};
use khairn_storage::{InMemorySecretStore, SecretStore, StorageDb};

fn multimodal_fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("fixtures")
        .join("rag-multimodal")
}

fn synthetic_png_bytes(width: u32, height: u32, text_kv: &str) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    out.extend_from_slice(&(ihdr.len() as u32).to_be_bytes());
    out.extend_from_slice(b"IHDR");
    out.extend_from_slice(&ihdr);
    out.extend_from_slice(&[0, 0, 0, 0]);

    let text_bytes = text_kv.as_bytes();
    out.extend_from_slice(&(text_bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(b"tEXt");
    out.extend_from_slice(text_bytes);
    out.extend_from_slice(&[0, 0, 0, 0]);

    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(b"IEND");
    out.extend_from_slice(&[0, 0, 0, 0]);
    out
}

#[test]
fn given_svg_and_png_images_when_indexed_then_grounds_qa_with_image_modality_citations() {
    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let embedder = MockEmbeddingEngine::new();
    let llm = MockLlmEngine::new();

    let svg_dir = multimodal_fixture_dir();
    assert!(index_local_source(&db, &embedder, &svg_dir, Some("Diagrams"), 10, |_| {}).is_ok());

    let Ok(tmp) = tempfile::tempdir() else {
        panic!("tempdir failed");
    };
    let png_path = tmp.path().join("roadmap_chart.png");
    assert!(std::fs::write(
        &png_path,
        synthetic_png_bytes(1024, 600, "Title\0QuarterFourRevenueChart"),
    )
    .is_ok());
    assert!(index_local_source(&db, &embedder, &png_path, Some("Roadmap PNG"), 20, |_| {}).is_ok());

    let qa = answer_question_grounded(
        &QaRequest {
            request_id: "mm-img".to_owned(),
            meeting_id: None,
            question: "What does the multimodal vision pipeline diagram show?".to_owned(),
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
            if ans.grounded
                && !ans.citations.is_empty()
                && ans.citations.iter().any(|c| c.span == "Image")
    ));

    let png_hits = retrieve_hybrid(
        &db,
        &embedder,
        "QuarterFourRevenueChart",
        &HybridSearchConfig::default(),
    );
    assert!(matches!(png_hits, Ok(ref list) if !list.is_empty()));
}

#[test]
fn given_slide_chunk_when_stored_and_cited_then_formats_slide_number_span() {
    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let embedder = MockEmbeddingEngine::new();
    let Ok(meeting) = db.create_meeting("Board Deck", CaptureMode::Replay, 1, "balanced", None)
    else {
        panic!("create meeting failed");
    };

    let src = khairn_domain::KnowledgeSource {
        id: SourceId::try_from_str("src-deck").unwrap_or_default(),
        path: "/tmp/board.pptx".to_owned(),
        label: "Board Deck".to_owned(),
        content_hash: "deck-h1".to_owned(),
        status: khairn_domain::IndexingStatus::Indexed,
        error_message: None,
        updated_at_ms: 5,
    };
    assert!(db.upsert_source(&src).is_ok());

    let slide_chunk = DocumentChunk {
        id: ChunkId::try_from_str("chk-slide-3").unwrap_or_default(),
        source_id: src.id.clone(),
        modality: Modality::Slide,
        content: "Annual security audit completed with zero cloud egress.".to_owned(),
        page: Some(3),
        line_start: None,
        line_end: None,
        blake3_hash: "slide3-hash".to_owned(),
    };
    assert_eq!(format_chunk_span(&slide_chunk), "Slide 3");
    assert_eq!(
        db.upsert_chunks(&src.id, std::slice::from_ref(&slide_chunk)),
        Ok(1)
    );
    if let Ok(vec) = embedder.embed(&slide_chunk.content) {
        assert!(db
            .upsert_chunk_embedding(&slide_chunk.id, &src.id, embedder.model_id(), &vec)
            .is_ok());
    }

    let llm = MockLlmEngine::new();
    let qa = answer_question_grounded(
        &QaRequest {
            request_id: "mm-slide".to_owned(),
            meeting_id: Some(meeting.id),
            question: "What did the annual security audit confirm?".to_owned(),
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
        Ok(ref ans) if ans.grounded && ans.citations.iter().any(|c| c.span == "Slide 3")
    ));
}

#[test]
fn given_phase5_models_secrets_and_hardware_profiles_then_behave_safely() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("tempdir failed");
    };
    assert!(std::fs::write(dir.path().join("gemma-4-12b-it.litertlm"), b"weights").is_ok());
    assert!(std::fs::write(dir.path().join("whisper-small.bin"), b"stt").is_ok());

    let discovered = discover_installed_models(dir.path());
    assert_eq!(discovered.len(), 2);
    assert!(discovered
        .iter()
        .any(|m| m.runtime == "litert-lm" && m.role == "llm"));
    assert!(discovered
        .iter()
        .any(|m| m.runtime == "whisper-cpp" && m.role == "stt"));

    let secrets = InMemorySecretStore::new();
    assert!(secrets.store_secret("vault.key", "top-secret-99").is_ok());
    assert!(!format!("{secrets:?}").contains("top-secret-99"));
    assert_eq!(
        secrets.load_secret("vault.key"),
        Ok(Some("top-secret-99".to_owned()))
    );
    assert!(secrets.delete_secret("vault.key").is_ok());

    assert_eq!(
        recommend_hardware_profile(4, 8_192, "cpu"),
        HardwareProfile::Lite
    );
    assert_eq!(
        recommend_hardware_profile(8, 16_384, "vulkan"),
        HardwareProfile::Balanced
    );
    assert_eq!(
        recommend_hardware_profile(8, 32_768, "cuda"),
        HardwareProfile::Pro
    );
}
