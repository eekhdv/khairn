#![allow(clippy::expect_used)]

use std::collections::HashSet;

use khairn_audio::WavReplayAudioAdapter;
use khairn_domain::{
    AudioCapturePort, CaptureMode, Citation, CitationId, CitationSourceKind, IndexingStatus,
    InferenceError, KnowledgeSource, KnowledgeStore, MeetingRepository, SettingsRepository,
    ShorthandBlock, ShorthandBlockId, SourceId, SttEngine,
};
use khairn_inference::{validate_loopback_endpoint, MockLlmEngine};
use khairn_notes::{export_meeting_markdown, synthesize_enhanced_block, verify_citations};
use khairn_rag::{chunk_text_content, fuse_rrf};
use khairn_storage::StorageDb;
use khairn_stt::MockSttEngine;

#[test]
fn given_replay_meeting_when_enhanced_then_layer0_shorthand_is_byte_for_byte_unchanged() {
    let db = StorageDb::open_in_memory().expect("open memory db");
    let meeting = db
        .create_meeting(
            "Quarterly Review",
            CaptureMode::Replay,
            1_000,
            "balanced",
            None,
        )
        .expect("create meeting");

    let mut audio = WavReplayAudioAdapter::synthetic_demo();
    let stt = MockSttEngine::new();
    while let Some(frame) = audio.next_frame().expect("next audio frame") {
        if let Some(seg) = stt.transcribe_frame(&meeting.id, &frame).expect("stt") {
            db.append_segment(&seg).expect("append segment");
        }
    }

    let original_text = "launch slip june 15?";
    let shorthand = ShorthandBlock {
        id: ShorthandBlockId::new(),
        meeting_id: meeting.id.clone(),
        order_index: 0,
        text: original_text.to_owned(),
        created_at_ms: 2_000,
        updated_at_ms: 2_000,
    };
    db.upsert_shorthand(&shorthand).expect("upsert shorthand");

    let segments = db.list_segments(&meeting.id).expect("list segments");
    let llm = MockLlmEngine::new();
    let enhanced =
        synthesize_enhanced_block(&shorthand, &segments, &llm, 1, 3_000).expect("enhance");
    db.save_enhanced_block(&enhanced).expect("save enhanced");

    let persisted_layer0 = db.list_shorthand(&meeting.id).expect("list layer0");
    assert_eq!(persisted_layer0.len(), 1);
    assert_eq!(persisted_layer0[0].text, original_text);

    let md = export_meeting_markdown(&meeting, &persisted_layer0, &[enhanced], &segments, &[]);
    assert!(md.contains("# Quarterly Review"));
    assert!(md.contains(original_text));
}

#[test]
fn given_default_settings_when_audio_deleted_then_transcript_and_search_remain_intact() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let recording_path = tmp.path().join("call.wav");
    std::fs::write(&recording_path, b"RIFF-TEST").expect("write recording");

    let db = StorageDb::open_in_memory().expect("open memory db");
    let settings = db.get_settings().expect("get settings");
    assert!(settings.retain_audio_by_default);

    let meeting = db
        .create_meeting(
            "Architecture Sync",
            CaptureMode::Replay,
            5_000,
            "balanced",
            recording_path.to_str(),
        )
        .expect("create meeting");
    assert!(meeting.audio_retained);

    let mut audio = WavReplayAudioAdapter::synthetic_demo();
    let stt = MockSttEngine::new();
    while let Some(frame) = audio.next_frame().expect("next frame") {
        if let Some(seg) = stt.transcribe_frame(&meeting.id, &frame).expect("stt") {
            db.append_segment(&seg).expect("append segment");
        }
    }

    let updated = db.delete_meeting_audio(&meeting.id).expect("delete audio");
    assert!(!updated.audio_retained);
    assert!(!recording_path.exists());

    let segs = db.list_segments(&meeting.id).expect("list segments");
    assert!(!segs.is_empty());

    let hits = db.search_history("PipeWire", 5).expect("search history");
    assert!(!hits.is_empty());
}

#[test]
fn given_cloud_and_loopback_urls_when_checked_then_enforces_zero_cloud_law() {
    assert!(validate_loopback_endpoint("http://127.0.0.1:11434").is_ok());
    assert!(validate_loopback_endpoint("http://[::1]:8080").is_ok());
    assert!(validate_loopback_endpoint("unix:///run/khairn/ollama.sock").is_ok());

    assert!(matches!(
        validate_loopback_endpoint("https://api.openai.com/v1"),
        Err(InferenceError::NonLoopbackEndpointRejected(_))
    ));
    assert!(matches!(
        validate_loopback_endpoint("http://192.168.1.42:11434"),
        Err(InferenceError::NonLoopbackEndpointRejected(_))
    ));
}

#[test]
fn given_markdown_doc_when_chunked_indexed_and_fused_then_citation_verifies() {
    let db = StorageDb::open_in_memory().expect("open memory db");
    let source_id = SourceId::try_from_str("src-adr").expect("source id");
    let source = KnowledgeSource {
        id: source_id.clone(),
        path: "/docs/adr.md".to_owned(),
        label: "ADR".to_owned(),
        content_hash: "blake3-demo".to_owned(),
        status: IndexingStatus::Indexed,
        error_message: None,
        updated_at_ms: 100,
    };
    db.upsert_source(&source).expect("upsert source");

    let chunks = chunk_text_content(
        &source_id,
        "Khairn stores embeddings in SQLite.\n\nRecordings remain on disk by default.",
    );
    assert_eq!(
        db.upsert_chunks(&source_id, &chunks)
            .expect("insert chunks"),
        2
    );

    let lexical = db
        .search_chunks_lexical("SQLite", 5)
        .expect("lexical search");
    let fused = fuse_rrf(&lexical, &lexical, 60.0, 5);
    assert!(!fused.is_empty());

    let valid_chunks: HashSet<String> = chunks.iter().map(|c| c.id.to_string()).collect();
    let cite = Citation {
        id: CitationId::new(),
        source_kind: CitationSourceKind::KnowledgeChunk,
        source_id: fused[0].chunk_id.to_string(),
        span: "L1".to_owned(),
        quote_excerpt: fused[0].snippet.clone(),
    };
    assert!(verify_citations(&[cite], &HashSet::new(), &valid_chunks).is_ok());
}

#[test]
fn given_loopback_ollama_server_when_enhanced_twice_then_revisions_increment_and_layer0_is_intact()
{
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use khairn_inference::OllamaLoopbackAdapter;
    use khairn_notes::synthesize_meeting_notes;

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback listener");
    let addr = listener.local_addr().expect("listener addr");

    let server = thread::spawn(move || {
        for reply in [
            r#"{"response":"launch date — draft June 15","model":"gemma4:e4b"}"#,
            r#"{"response":"launch date — confirmed June 15 by Alex","model":"gemma4:e4b"}"#,
        ] {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req = Vec::new();
                let _ = stream.read_to_end(&mut req);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        }
    });

    let adapter = OllamaLoopbackAdapter::new(
        &format!("http://{addr}"),
        "gemma4:e4b",
        "embeddinggemma",
        384,
    )
    .expect("construct loopback adapter");

    let db = StorageDb::open_in_memory().expect("open db");
    let meeting = db
        .create_meeting(
            "Loopback Sync",
            CaptureMode::Replay,
            1_000,
            "balanced",
            None,
        )
        .expect("create meeting");

    let mut audio = WavReplayAudioAdapter::synthetic_demo();
    let stt = MockSttEngine::new();
    while let Some(frame) = audio.next_frame().expect("frame") {
        if let Some(seg) = stt.transcribe_frame(&meeting.id, &frame).expect("stt") {
            db.append_segment(&seg).expect("append segment");
        }
    }

    let original_text = "launch date";
    let shorthand = ShorthandBlock {
        id: ShorthandBlockId::new(),
        meeting_id: meeting.id.clone(),
        order_index: 0,
        text: original_text.to_owned(),
        created_at_ms: 2_000,
        updated_at_ms: 2_000,
    };
    db.upsert_shorthand(&shorthand).expect("upsert shorthand");

    let segments = db.list_segments(&meeting.id).expect("segments");
    let rev1 = synthesize_meeting_notes(
        std::slice::from_ref(&shorthand),
        &segments,
        &[],
        &adapter,
        || false,
        3_000,
    )
    .expect("rev1 synthesis");
    assert_eq!(rev1.len(), 1);
    assert_eq!(rev1[0].revision, 1);
    db.save_enhanced_block(&rev1[0]).expect("save rev1");

    let rev2 = synthesize_meeting_notes(
        std::slice::from_ref(&shorthand),
        &segments,
        &rev1,
        &adapter,
        || false,
        4_000,
    )
    .expect("rev2 synthesis");
    let _ = server.join();
    assert_eq!(rev2.len(), 1);
    assert_eq!(rev2[0].revision, 2);
    assert!(rev2[0].content.contains("confirmed June 15 by Alex"));
    db.save_enhanced_block(&rev2[0]).expect("save rev2");

    let persisted = db.list_shorthand(&meeting.id).expect("layer0");
    assert_eq!(persisted[0].text, original_text);

    let md = export_meeting_markdown(&meeting, &persisted, &rev2, &[], &[]);
    assert!(md.contains("confirmed June 15 by Alex"));
}
