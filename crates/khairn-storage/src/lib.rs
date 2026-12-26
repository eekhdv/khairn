#![forbid(unsafe_code)]

pub mod db;
pub mod knowledge_repo;
pub mod meeting_repo;
pub mod paths;
pub mod settings_repo;

pub use db::StorageDb;
pub use paths::KhairnPaths;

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
}
