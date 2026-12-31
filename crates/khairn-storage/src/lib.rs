#![forbid(unsafe_code)]

pub mod context_card_repo;
pub mod db;
pub mod knowledge_repo;
pub mod meeting_repo;
pub mod paths;
pub mod secrets;
pub mod settings_repo;

pub use db::StorageDb;
pub use paths::KhairnPaths;
pub use secrets::{
    default_secret_store, format_security_add_command, validate_secret_key, InMemorySecretStore,
    LinuxSecretServiceStore, MacOsKeychainStore, SecretStore,
};

#[cfg(test)]
mod tests {
    use khairn_domain::{
        CaptureMode, KnowledgeStore, MeetingRepository, SegmentId, SettingsRepository,
        ShorthandBlock, ShorthandBlockId, Speaker, TranscriptSegment,
    };

    use super::*;

    #[test]
    fn given_fresh_db_when_settings_read_then_audio_is_retained_by_default() {
        let db = StorageDb::open_in_memory();
        assert!(db.is_ok());
        if let Ok(store) = db {
            let settings = store.get_settings();
            assert!(settings.is_ok());
            if let Ok(s) = settings {
                assert!(s.retain_audio_by_default);
            }
        }
    }

    #[test]
    fn given_saved_meeting_when_audio_deleted_then_transcript_and_shorthand_survive() {
        let tmp = tempfile::tempdir();
        assert!(tmp.is_ok());
        if let (Ok(dir), Ok(store)) = (tmp, StorageDb::open_in_memory()) {
            let audio_file = dir.path().join("demo.wav");
            assert!(std::fs::write(&audio_file, b"RIFF").is_ok());

            let created = store.create_meeting(
                "Design Review",
                CaptureMode::Replay,
                1_000,
                "balanced",
                audio_file.to_str(),
            );
            assert!(created.is_ok());
            if let Ok(meeting) = created {
                assert!(meeting.audio_retained);

                let seg = TranscriptSegment {
                    id: SegmentId::new(),
                    meeting_id: meeting.id.clone(),
                    speaker: Speaker::RemoteParticipants,
                    text: "Ship SQLite WAL migration on Friday".to_owned(),
                    start_ms: 0,
                    end_ms: 2_000,
                    is_final: true,
                    speaker_id: None,
                    speaker_label: None,
                };
                assert!(store.append_segment(&seg).is_ok());

                let sh = ShorthandBlock {
                    id: ShorthandBlockId::new(),
                    meeting_id: meeting.id.clone(),
                    order_index: 0,
                    text: "friday sqlite".to_owned(),
                    created_at_ms: 1_500,
                    updated_at_ms: 1_500,
                };
                assert!(store.upsert_shorthand(&sh).is_ok());

                let after_delete = store.delete_meeting_audio(&meeting.id);
                assert!(after_delete.is_ok());
                if let Ok(updated) = after_delete {
                    assert!(!updated.audio_retained);
                    assert_eq!(updated.audio_path, None);
                    assert!(!audio_file.exists());
                }

                let segs = store.list_segments(&meeting.id);
                assert!(matches!(segs, Ok(ref list) if list.len() == 1));
                let notes = store.list_shorthand(&meeting.id);
                assert!(matches!(notes, Ok(ref list) if list.len() == 1));

                let hits = store.search_history("SQLite", 5);
                assert!(matches!(hits, Ok(ref list) if list.len() == 1));
            }
        }
    }

    #[test]
    fn given_unchanged_chunk_hash_when_upserted_again_then_skips_reindexing() {
        let store = StorageDb::open_in_memory();
        assert!(store.is_ok());
        if let Ok(db) = store {
            let src = khairn_domain::KnowledgeSource {
                id: khairn_domain::SourceId::try_from_str("src-doc").unwrap_or_default(),
                path: "/tmp/spec.md".to_owned(),
                label: "Spec".to_owned(),
                content_hash: "abc".to_owned(),
                status: khairn_domain::IndexingStatus::Indexed,
                error_message: None,
                updated_at_ms: 1,
            };
            assert!(db.upsert_source(&src).is_ok());

            let chunk = khairn_domain::DocumentChunk {
                id: khairn_domain::ChunkId::try_from_str("chk-1").unwrap_or_default(),
                source_id: src.id.clone(),
                modality: khairn_domain::Modality::Text,
                content: "Khairn keeps audio local".to_owned(),
                page: None,
                line_start: Some(1),
                line_end: Some(1),
                blake3_hash: "hash-v1".to_owned(),
            };
            assert_eq!(
                db.upsert_chunks(&src.id, std::slice::from_ref(&chunk)),
                Ok(1)
            );
            assert_eq!(db.upsert_chunks(&src.id, &[chunk]), Ok(0));
            let hits = db.search_chunks_lexical("Khairn", 5);
            assert!(matches!(hits, Ok(ref list) if list.len() == 1));
        }
    }

    #[test]
    fn given_audio_path_outside_recordings_dir_when_deleted_then_rejects_and_keeps_external_file() {
        let tmp = tempfile::tempdir();
        assert!(tmp.is_ok());
        if let Ok(dir) = tmp {
            let recordings_dir = dir.path().join("recordings");
            assert!(std::fs::create_dir_all(&recordings_dir).is_ok());
            let external_secret = dir.path().join("keep-me.txt");
            assert!(std::fs::write(&external_secret, b"do not delete").is_ok());

            let db = StorageDb::open_in_memory_with_recordings_dir(&recordings_dir);
            assert!(db.is_ok());
            if let Ok(store) = db {
                let meeting = store.create_meeting(
                    "Traversal Test",
                    CaptureMode::Replay,
                    1_000,
                    "balanced",
                    external_secret.to_str(),
                );
                assert!(meeting.is_ok());
                if let Ok(m) = meeting {
                    let res = store.delete_meeting_audio(&m.id);
                    assert!(matches!(res, Err(khairn_domain::StorageError::Io(_))));
                    assert!(external_secret.exists());
                }
            }
        }
    }

    #[test]
    fn given_meeting_with_transcript_when_deleted_then_removes_row_and_fts_entry() {
        let store = StorageDb::open_in_memory();
        assert!(store.is_ok());
        if let Ok(db) = store {
            let created =
                db.create_meeting("Cleanup Test", CaptureMode::Replay, 10, "balanced", None);
            assert!(created.is_ok());
            if let Ok(meeting) = created {
                let seg = TranscriptSegment {
                    id: SegmentId::new(),
                    meeting_id: meeting.id.clone(),
                    speaker: Speaker::SelfUser,
                    text: "unique deletion marker token".to_owned(),
                    start_ms: 0,
                    end_ms: 1_000,
                    is_final: true,
                    speaker_id: None,
                    speaker_label: None,
                };
                assert!(db.append_segment(&seg).is_ok());
                assert!(
                    matches!(db.search_history("deletion marker", 5), Ok(ref h) if h.len() == 1)
                );
                assert!(db.delete_meeting(&meeting.id, false).is_ok());
                assert!(matches!(
                    db.get_meeting(&meeting.id),
                    Err(khairn_domain::StorageError::NotFound(_))
                ));
                assert!(
                    matches!(db.search_history("deletion marker", 5), Ok(ref h) if h.is_empty())
                );
            }
        }
    }

    #[test]
    fn given_existing_db_file_when_reopened_then_migrations_are_idempotent() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let db_path = dir.path().join("khairn-test.db");
        let first = StorageDb::open_file(&db_path);
        assert!(first.is_ok());
        drop(first);

        let second = StorageDb::open_file(&db_path);
        assert!(second.is_ok());
        if let Ok(db) = second {
            let meta = db.get_embedding_index_meta();
            assert!(matches!(meta, Ok(None)));
        }
    }

    #[test]
    fn given_chunk_embeddings_when_searched_then_ranks_by_cosine_and_filters_model() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let src = khairn_domain::KnowledgeSource {
            id: khairn_domain::SourceId::try_from_str("src-vec").unwrap_or_default(),
            path: "/tmp/vec.md".to_owned(),
            label: "Vec".to_owned(),
            content_hash: "h1".to_owned(),
            status: khairn_domain::IndexingStatus::Indexed,
            error_message: None,
            updated_at_ms: 100,
        };
        assert!(db.upsert_source(&src).is_ok());

        let c1 = khairn_domain::DocumentChunk {
            id: khairn_domain::ChunkId::try_from_str("chk-near").unwrap_or_default(),
            source_id: src.id.clone(),
            modality: khairn_domain::Modality::Text,
            content: "Enterprise SLA uptime".to_owned(),
            page: None,
            line_start: Some(1),
            line_end: Some(1),
            blake3_hash: "bh1".to_owned(),
        };
        let c2 = khairn_domain::DocumentChunk {
            id: khairn_domain::ChunkId::try_from_str("chk-far").unwrap_or_default(),
            source_id: src.id.clone(),
            modality: khairn_domain::Modality::Text,
            content: "Tomato garden care".to_owned(),
            page: None,
            line_start: Some(3),
            line_end: Some(3),
            blake3_hash: "bh2".to_owned(),
        };
        assert_eq!(db.upsert_chunks(&src.id, &[c1.clone(), c2.clone()]), Ok(2));

        assert!(db
            .upsert_chunk_embedding(&c1.id, &src.id, "model-a", &[1.0, 0.0, 0.0])
            .is_ok());
        assert!(db
            .upsert_chunk_embedding(&c2.id, &src.id, "model-a", &[0.0, 1.0, 0.0])
            .is_ok());

        let meta = khairn_domain::EmbeddingIndexMeta {
            embedding_model_id: "model-a".to_owned(),
            embedding_dim: 3,
            updated_at_ms: 120,
        };
        assert!(db.set_embedding_index_meta(&meta).is_ok());
        assert_eq!(db.get_embedding_index_meta(), Ok(Some(meta)));

        let hits = db.search_chunks_vector(&[0.95, 0.05, 0.0], "model-a", 5);
        assert!(matches!(hits, Ok(ref list) if list.len() == 2 && list[0].chunk_id == c1.id));

        // Mismatched model or dimension returns no vectors cleanly.
        assert!(matches!(
            db.search_chunks_vector(&[0.95, 0.05, 0.0], "model-b", 5),
            Ok(ref list) if list.is_empty()
        ));
        assert!(matches!(
            db.search_chunks_vector(&[1.0, 0.0], "model-a", 5),
            Ok(ref list) if list.is_empty()
        ));
    }

    #[test]
    fn given_stale_chunk_when_pruned_then_removes_from_table_fts_and_embeddings() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let src = khairn_domain::KnowledgeSource {
            id: khairn_domain::SourceId::try_from_str("src-prune").unwrap_or_default(),
            path: "/tmp/prune.md".to_owned(),
            label: "Prune".to_owned(),
            content_hash: "hp1".to_owned(),
            status: khairn_domain::IndexingStatus::Indexed,
            error_message: None,
            updated_at_ms: 1,
        };
        assert!(db.upsert_source(&src).is_ok());
        assert!(matches!(
            db.find_source_by_path("/tmp/prune.md"),
            Ok(Some(ref found)) if found.id == src.id
        ));

        let keep = khairn_domain::DocumentChunk {
            id: khairn_domain::ChunkId::try_from_str("chk-keep").unwrap_or_default(),
            source_id: src.id.clone(),
            modality: khairn_domain::Modality::Text,
            content: "Keep this paragraph".to_owned(),
            page: None,
            line_start: Some(1),
            line_end: Some(1),
            blake3_hash: "hk".to_owned(),
        };
        let stale = khairn_domain::DocumentChunk {
            id: khairn_domain::ChunkId::try_from_str("chk-stale").unwrap_or_default(),
            source_id: src.id.clone(),
            modality: khairn_domain::Modality::Text,
            content: "Obsolete uniquetokenalpha paragraph".to_owned(),
            page: None,
            line_start: Some(3),
            line_end: Some(3),
            blake3_hash: "hs".to_owned(),
        };
        assert_eq!(
            db.upsert_chunks(&src.id, &[keep.clone(), stale.clone()]),
            Ok(2)
        );
        assert!(db
            .upsert_chunk_embedding(&stale.id, &src.id, "model-a", &[1.0, 0.0])
            .is_ok());

        assert_eq!(
            db.prune_stale_chunks(&src.id, std::slice::from_ref(&keep.id)),
            Ok(1)
        );
        assert!(matches!(
            db.search_chunks_lexical("uniquetokenalpha", 5),
            Ok(ref list) if list.is_empty()
        ));
        assert!(matches!(
            db.list_chunks_by_source(&src.id),
            Ok(ref list) if list.len() == 1 && list[0].id == keep.id
        ));
    }

    #[test]
    fn given_punctuation_only_fts_query_when_searched_then_returns_empty_ok() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        assert!(matches!(
            db.search_chunks_lexical("??? \"\"\" ---", 5),
            Ok(ref list) if list.is_empty()
        ));
    }

    #[test]
    fn given_context_cards_when_saved_pinned_and_dismissed_then_persists_with_citations() {
        use khairn_domain::{
            CardId, Citation, CitationId, CitationSourceKind, ContextCard, ContextCardRepository,
        };

        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let Ok(meeting) = db.create_meeting("RAG Sync", CaptureMode::Replay, 50, "balanced", None)
        else {
            panic!("create meeting failed");
        };

        let card_a = ContextCard {
            id: CardId::try_from_str("card-a").unwrap_or_default(),
            meeting_id: meeting.id.clone(),
            title: "SLA Reference".to_owned(),
            summary: "99.9% uptime SLA target".to_owned(),
            citations: vec![Citation {
                id: CitationId::try_from_str("cit-a").unwrap_or_default(),
                source_kind: CitationSourceKind::KnowledgeChunk,
                source_id: "chk-sla".to_owned(),
                span: "L1-L2".to_owned(),
                quote_excerpt: "99.9% uptime".to_owned(),
            }],
            pinned: false,
            dismissed: false,
            created_at_ms: 100,
        };
        let card_b = ContextCard {
            id: CardId::try_from_str("card-b").unwrap_or_default(),
            meeting_id: meeting.id.clone(),
            title: "Launch Date".to_owned(),
            summary: "June 15 launch window".to_owned(),
            citations: vec![Citation {
                id: CitationId::try_from_str("cit-b").unwrap_or_default(),
                source_kind: CitationSourceKind::KnowledgeChunk,
                source_id: "chk-launch".to_owned(),
                span: "L1-L1".to_owned(),
                quote_excerpt: "June 15".to_owned(),
            }],
            pinned: false,
            dismissed: false,
            created_at_ms: 200,
        };
        assert!(db.save_context_card(&card_a).is_ok());
        assert!(db.save_context_card(&card_b).is_ok());

        let pinned = db.pin_context_card(&card_a.id, true);
        assert!(matches!(pinned, Ok(ref c) if c.pinned && c.citations.len() == 1));

        let listed = db.list_context_cards(&meeting.id);
        assert!(matches!(
            listed,
            Ok(ref list) if list.len() == 2 && list[0].id == card_a.id && list[0].citations.len() == 1
        ));

        assert!(db.dismiss_context_card(&card_b.id).is_ok());
        let after_dismiss = db.list_context_cards(&meeting.id);
        assert!(matches!(
            after_dismiss,
            Ok(ref list) if list.len() == 2 && list[1].id == card_b.id && list[1].dismissed
        ));

        let missing_id = CardId::try_from_str("card-missing").unwrap_or_default();
        assert!(matches!(
            db.dismiss_context_card(&missing_id),
            Err(khairn_domain::StorageError::NotFound(_))
        ));
    }

    #[test]
    fn given_saved_meeting_when_renamed_then_persists_title_and_rejects_empty_or_missing() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let Ok(meeting) =
            db.create_meeting("Untitled Meeting", CaptureMode::MicOnly, 100, "lite", None)
        else {
            panic!("create meeting failed");
        };

        let renamed = db.rename_meeting(&meeting.id, "  Q1 Roadmap Sync  ");
        assert!(matches!(
            renamed,
            Ok(ref m) if m.title == "Q1 Roadmap Sync"
        ));
        let reloaded = db.get_meeting(&meeting.id);
        assert!(matches!(
            reloaded,
            Ok(ref m) if m.title == "Q1 Roadmap Sync"
        ));

        let empty_res = db.rename_meeting(&meeting.id, "   ");
        assert!(matches!(
            empty_res,
            Err(khairn_domain::StorageError::Database(_))
        ));

        let missing_id = khairn_domain::MeetingId::try_from_str("mtg-missing").unwrap_or_default();
        let missing_res = db.rename_meeting(&missing_id, "Ghost");
        assert!(matches!(
            missing_res,
            Err(khairn_domain::StorageError::NotFound(_))
        ));
    }

    #[test]
    fn given_fresh_db_when_stt_language_updated_then_defaults_auto_and_persists_supported_codes() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let Ok(mut settings) = db.get_settings() else {
            panic!("read settings failed");
        };
        assert_eq!(settings.stt_language, "auto");

        settings.stt_language = "en".to_owned();
        let updated_en = db.update_settings(&settings);
        assert!(matches!(updated_en, Ok(ref s) if s.stt_language == "en"));
        assert!(matches!(db.get_settings(), Ok(ref s) if s.stt_language == "en"));

        settings.stt_language = "RU".to_owned();
        let updated_ru = db.update_settings(&settings);
        assert!(matches!(updated_ru, Ok(ref s) if s.stt_language == "ru"));
        assert!(matches!(db.get_settings(), Ok(ref s) if s.stt_language == "ru"));

        settings.stt_language = "xx-invalid".to_owned();
        let updated_fallback = db.update_settings(&settings);
        assert!(matches!(updated_fallback, Ok(ref s) if s.stt_language == "auto"));
    }

    #[test]
    fn given_saved_meeting_when_summary_set_then_persists_and_returns_not_found_for_missing() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let Ok(meeting) =
            db.create_meeting("Summary Test", CaptureMode::Dual, 100, "balanced", None)
        else {
            panic!("create meeting failed");
        };
        assert_eq!(meeting.summary, None);

        let updated = db.set_meeting_summary(&meeting.id, "  Agreed to ship Friday.  ");
        assert!(matches!(
            updated,
            Ok(ref m) if m.summary.as_deref() == Some("Agreed to ship Friday.")
        ));
        assert!(matches!(
            db.get_meeting(&meeting.id),
            Ok(ref m) if m.summary.as_deref() == Some("Agreed to ship Friday.")
        ));
        assert!(matches!(
            db.list_meetings(5),
            Ok(ref list) if list.len() == 1 && list[0].summary.as_deref() == Some("Agreed to ship Friday.")
        ));

        let missing_id = khairn_domain::MeetingId::try_from_str("mtg-missing").unwrap_or_default();
        assert!(matches!(
            db.set_meeting_summary(&missing_id, "Ghost"),
            Err(khairn_domain::StorageError::NotFound(_))
        ));
    }

    #[test]
    fn given_fresh_db_when_quick_notes_setting_toggled_then_defaults_true_and_persists() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let Ok(mut settings) = db.get_settings() else {
            panic!("read settings failed");
        };
        assert!(settings.open_quick_notes_on_record);

        settings.open_quick_notes_on_record = false;
        let updated_off = db.update_settings(&settings);
        assert!(matches!(updated_off, Ok(ref s) if !s.open_quick_notes_on_record));
        assert!(matches!(db.get_settings(), Ok(ref s) if !s.open_quick_notes_on_record));

        settings.open_quick_notes_on_record = true;
        let updated_on = db.update_settings(&settings);
        assert!(matches!(updated_on, Ok(ref s) if s.open_quick_notes_on_record));
        assert!(matches!(db.get_settings(), Ok(ref s) if s.open_quick_notes_on_record));
    }

    #[test]
    fn given_stopped_draft_with_shorthand_when_promoted_then_preserves_notes_and_starts_recording()
    {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let Ok(created) =
            db.create_meeting("Agenda Draft", CaptureMode::MicOnly, 100, "balanced", None)
        else {
            panic!("create draft failed");
        };
        let Ok(stopped) = db.stop_meeting(&created.id, 100) else {
            panic!("stop draft failed");
        };
        let sh = ShorthandBlock {
            id: ShorthandBlockId::new(),
            meeting_id: stopped.id.clone(),
            order_index: 0,
            text: "Confirm launch blockers".to_owned(),
            created_at_ms: 110,
            updated_at_ms: 110,
        };
        assert!(db.upsert_shorthand(&sh).is_ok());

        let promoted = db.promote_draft_meeting_to_recording(
            &stopped.id,
            "Launch Readiness",
            CaptureMode::Dual,
            250,
            "pro",
        );
        assert!(matches!(
            promoted,
            Ok(ref m)
                if m.state == khairn_domain::MeetingState::Recording
                    && m.title == "Launch Readiness"
                    && m.capture_mode == CaptureMode::Dual
                    && m.started_at_ms == 250
                    && m.ended_at_ms.is_none()
                    && m.profile_used == "pro"
        ));

        let notes = db.list_shorthand(&stopped.id);
        assert!(matches!(
            notes,
            Ok(ref list) if list.len() == 1 && list[0].text == "Confirm launch blockers"
        ));
    }

    #[test]
    fn given_fresh_db_when_auto_record_settings_updated_then_persists_rules_and_grace_secs() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let Ok(mut settings) = db.get_settings() else {
            panic!("read settings failed");
        };
        assert!(!settings.auto_record_enabled);
        assert_eq!(
            settings.auto_record_mode,
            khairn_domain::AutoRecordMode::Ask
        );
        assert_eq!(settings.auto_record_grace_secs, 20);
        assert!(settings.follow_device_switches);
        assert_eq!(settings.watched_apps.len(), 5);

        settings.auto_record_enabled = true;
        settings.auto_record_mode = khairn_domain::AutoRecordMode::Auto;
        settings.auto_record_grace_secs = 42;
        settings.follow_device_switches = false;
        settings.suppressed_apps = vec!["slack".to_owned()];
        settings.watched_apps.push(khairn_domain::WatchedAppRule {
            id: "element".to_owned(),
            label: "Element Call".to_owned(),
            enabled: true,
            is_custom: true,
        });

        let saved = db.update_settings(&settings);
        assert!(matches!(
            saved,
            Ok(ref s)
                if s.auto_record_enabled
                    && s.auto_record_mode == khairn_domain::AutoRecordMode::Auto
                    && s.auto_record_grace_secs == 20
                    && !s.follow_device_switches
                    && s.suppressed_apps == vec!["slack".to_owned()]
                    && s.watched_apps.len() == 6
        ));
        let reloaded = db.get_settings();
        assert!(matches!(
            reloaded,
            Ok(ref s)
                if s.auto_record_enabled
                    && s.auto_record_mode == khairn_domain::AutoRecordMode::Auto
                    && !s.follow_device_switches
                    && s.watched_apps.iter().any(|r| r.id == "element" && r.is_custom)
        ));
    }

    #[test]
    fn given_auto_meeting_when_discarded_then_removes_meeting_segments_and_fts_rows() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let Ok(meeting) =
            db.create_meeting("Zoom · 14:00", CaptureMode::Dual, 100, "balanced", None)
        else {
            panic!("create meeting failed");
        };
        assert!(db
            .set_meeting_trigger_metadata(
                &meeting.id,
                khairn_domain::RecordingTrigger::Auto,
                Some("Zoom"),
            )
            .is_ok());
        let fetched = db.get_meeting(&meeting.id);
        assert!(matches!(
            fetched,
            Ok(ref m)
                if m.trigger_source == khairn_domain::RecordingTrigger::Auto
                    && m.detected_app.as_deref() == Some("Zoom")
        ));

        let seg = TranscriptSegment {
            id: SegmentId::new(),
            meeting_id: meeting.id.clone(),
            speaker: Speaker::RemoteParticipants,
            text: "accidental discard marker".to_owned(),
            start_ms: 0,
            end_ms: 1_000,
            is_final: true,
            speaker_id: None,
            speaker_label: None,
        };
        assert!(db.append_segment(&seg).is_ok());
        assert!(db.discard_meeting_completely(&meeting.id).is_ok());
        assert!(matches!(
            db.get_meeting(&meeting.id),
            Err(khairn_domain::StorageError::NotFound(_))
        ));
        assert!(matches!(db.search_history("accidental discard", 5), Ok(ref h) if h.is_empty()));
        assert!(db.discard_meeting_completely(&meeting.id).is_ok());
    }

    #[test]
    fn given_v070_migration_when_using_pause_speakers_and_calendar_then_persists_cleanly() {
        use khairn_domain::MeetingState;
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open db failed");
        };
        let Ok(meeting) =
            db.create_meeting("Sync", CaptureMode::Dual, 1_000, "balanced", None)
        else {
            panic!("create meeting failed");
        };

        let paused = db.set_meeting_paused(&meeting.id, true, 42_500);
        assert!(matches!(
            paused,
            Ok(ref m) if m.state == MeetingState::Paused && m.active_duration_ms == Some(42_500)
        ));
        let resumed = db.set_meeting_paused(&meeting.id, false, 42_500);
        assert!(matches!(
            resumed,
            Ok(ref m) if m.state == MeetingState::Recording && m.active_duration_ms == Some(42_500)
        ));

        let attendees = vec!["Alex".to_owned(), "Sam".to_owned()];
        assert!(db
            .set_meeting_calendar_context(&meeting.id, Some("uid-123"), &attendees)
            .is_ok());
        let fetched = db.get_meeting(&meeting.id);
        assert!(matches!(
            fetched,
            Ok(ref m) if m.calendar_event_uid.as_deref() == Some("uid-123")
                && m.calendar_attendees == attendees
        ));

        let seg = TranscriptSegment {
            id: SegmentId::new(),
            meeting_id: meeting.id.clone(),
            speaker: Speaker::RemoteParticipants,
            text: "Hello from the remote speaker.".to_owned(),
            start_ms: 1_000,
            end_ms: 2_500,
            is_final: true,
            speaker_id: Some("remote_1".to_owned()),
            speaker_label: None,
        };
        assert!(db.append_segment(&seg).is_ok());
        let inserted = db.upsert_meeting_speaker(&meeting.id, "remote_1", "Speaker 1");
        assert!(matches!(inserted, Ok(ref s) if s.label == "Speaker 1"));

        let renamed = db.rename_meeting_speaker(&meeting.id, "remote_1", "Alex");
        assert!(matches!(renamed, Ok(ref list) if list.len() == 1 && list[0].label == "Alex"));

        // upsert_meeting_speaker must NOT overwrite a manual rename.
        let kept = db.upsert_meeting_speaker(&meeting.id, "remote_1", "Speaker 1");
        assert!(matches!(kept, Ok(ref s) if s.label == "Alex"));

        let segments = db.list_segments(&meeting.id);
        assert!(matches!(
            segments,
            Ok(ref list) if list.len() == 1 && list[0].speaker_label.as_deref() == Some("Alex")
        ));

        let stopped = db.stop_meeting(&meeting.id, 90_000);
        assert!(matches!(stopped, Ok(ref m) if m.state == MeetingState::Stopped));

        let mut settings = db.get_settings().unwrap_or_default();
        assert!(!settings.calendar_enabled);
        assert!(settings.calendar_auto_title);
        assert!(settings.diarization_enabled);
        settings.calendar_enabled = true;
        settings.diarization_enabled = false;
        let saved = db.update_settings(&settings);
        assert!(matches!(
            saved,
            Ok(ref s) if s.calendar_enabled && !s.diarization_enabled
        ));
    }

    #[test]
    fn given_orphaned_staging_files_when_cleaned_then_removes_wav_part_only() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let paths = KhairnPaths::from_roots(
            &dir.path().join("data"),
            &dir.path().join("config"),
            &dir.path().join("cache"),
        );
        assert!(paths.ensure_dirs().is_ok());
        let orphan = paths.staging_dir.join("abc.wav.part");
        let keep = paths.staging_dir.join("note.txt");
        assert!(std::fs::write(&orphan, b"RIFF").is_ok());
        assert!(std::fs::write(&keep, b"keep").is_ok());

        let removed = paths.cleanup_staging_orphans();
        assert_eq!(removed, 1);
        assert!(!orphan.exists());
        assert!(keep.exists());
    }
}
