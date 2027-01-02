use crate::errors::StorageError;
use crate::ids::{CardId, ChunkId, MeetingId, SegmentId, ShorthandBlockId, SourceId};
use crate::knowledge::{
    ContextCard, DocumentChunk, EmbeddingIndexMeta, KnowledgeSource, RankedChunkHit,
};
use crate::meeting::{
    CaptureMode, Meeting, MeetingSearchHit, MeetingSpeaker, MeetingSummary, TranscriptSegment,
};
use crate::notes::{EnhancedBlock, ShorthandBlock};
use crate::settings::UserSettings;

pub trait MeetingRepository: Send + Sync {
    fn create_meeting(
        &self,
        title: &str,
        capture_mode: CaptureMode,
        started_at_ms: i64,
        profile_used: &str,
        audio_path: Option<&str>,
    ) -> Result<Meeting, StorageError>;

    fn stop_meeting(
        &self,
        meeting_id: &MeetingId,
        ended_at_ms: i64,
    ) -> Result<Meeting, StorageError>;

    fn set_meeting_paused(
        &self,
        meeting_id: &MeetingId,
        paused: bool,
        active_duration_ms: i64,
    ) -> Result<Meeting, StorageError>;

    fn set_meeting_active_duration(
        &self,
        meeting_id: &MeetingId,
        active_duration_ms: i64,
    ) -> Result<(), StorageError>;

    fn set_meeting_calendar_context(
        &self,
        meeting_id: &MeetingId,
        event_uid: Option<&str>,
        attendees: &[String],
    ) -> Result<(), StorageError>;

    fn upsert_meeting_speaker(
        &self,
        meeting_id: &MeetingId,
        speaker_id: &str,
        label: &str,
    ) -> Result<MeetingSpeaker, StorageError>;

    fn rename_meeting_speaker(
        &self,
        meeting_id: &MeetingId,
        speaker_id: &str,
        label: &str,
    ) -> Result<Vec<MeetingSpeaker>, StorageError>;

    fn list_meeting_speakers(
        &self,
        meeting_id: &MeetingId,
    ) -> Result<Vec<MeetingSpeaker>, StorageError>;

    fn promote_draft_meeting_to_recording(
        &self,
        meeting_id: &MeetingId,
        title: &str,
        capture_mode: CaptureMode,
        started_at_ms: i64,
        profile_used: &str,
    ) -> Result<Meeting, StorageError>;

    fn rename_meeting(&self, meeting_id: &MeetingId, title: &str) -> Result<Meeting, StorageError>;

    fn set_meeting_summary(
        &self,
        meeting_id: &MeetingId,
        summary: &str,
    ) -> Result<Meeting, StorageError>;

    fn get_meeting(&self, meeting_id: &MeetingId) -> Result<Meeting, StorageError>;

    fn list_meetings(&self, limit: usize) -> Result<Vec<MeetingSummary>, StorageError>;

    fn delete_meeting_audio(&self, meeting_id: &MeetingId) -> Result<Meeting, StorageError>;

    fn delete_meeting(
        &self,
        meeting_id: &MeetingId,
        delete_audio: bool,
    ) -> Result<(), StorageError>;

    fn append_segment(&self, segment: &TranscriptSegment) -> Result<(), StorageError>;

    fn update_segment_speaker(
        &self,
        segment_id: &SegmentId,
        speaker_id: &str,
    ) -> Result<(), StorageError>;

    fn list_segments(&self, meeting_id: &MeetingId)
        -> Result<Vec<TranscriptSegment>, StorageError>;

    fn upsert_shorthand(&self, block: &ShorthandBlock) -> Result<(), StorageError>;

    fn delete_shorthand(
        &self,
        meeting_id: &MeetingId,
        block_id: &ShorthandBlockId,
    ) -> Result<(), StorageError>;

    fn list_shorthand(&self, meeting_id: &MeetingId) -> Result<Vec<ShorthandBlock>, StorageError>;

    fn save_enhanced_block(&self, block: &EnhancedBlock) -> Result<(), StorageError>;

    fn list_enhanced_blocks(
        &self,
        meeting_id: &MeetingId,
    ) -> Result<Vec<EnhancedBlock>, StorageError>;

    fn search_history(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<MeetingSearchHit>, StorageError>;
}

pub trait SettingsRepository: Send + Sync {
    fn get_settings(&self) -> Result<UserSettings, StorageError>;
    fn update_settings(&self, settings: &UserSettings) -> Result<UserSettings, StorageError>;
}

pub trait KnowledgeStore: Send + Sync {
    fn upsert_source(&self, source: &KnowledgeSource) -> Result<(), StorageError>;
    fn find_source_by_path(&self, path: &str) -> Result<Option<KnowledgeSource>, StorageError>;
    fn get_source(&self, source_id: &SourceId) -> Result<KnowledgeSource, StorageError>;
    fn list_sources(&self) -> Result<Vec<KnowledgeSource>, StorageError>;
    fn remove_source(&self, source_id: &SourceId) -> Result<(), StorageError>;
    fn upsert_chunks(
        &self,
        source_id: &SourceId,
        chunks: &[DocumentChunk],
    ) -> Result<usize, StorageError>;
    fn list_chunks_by_source(
        &self,
        source_id: &SourceId,
    ) -> Result<Vec<DocumentChunk>, StorageError>;
    fn get_chunks_by_ids(&self, chunk_ids: &[ChunkId]) -> Result<Vec<DocumentChunk>, StorageError>;
    fn prune_stale_chunks(
        &self,
        source_id: &SourceId,
        keep_chunk_ids: &[ChunkId],
    ) -> Result<usize, StorageError>;
    fn upsert_chunk_embedding(
        &self,
        chunk_id: &ChunkId,
        source_id: &SourceId,
        model_id: &str,
        vector: &[f32],
    ) -> Result<(), StorageError>;
    fn list_chunks_missing_embedding(
        &self,
        model_id: &str,
        expected_dim: usize,
    ) -> Result<Vec<DocumentChunk>, StorageError>;
    fn delete_stale_chunk_embeddings(
        &self,
        keep_model_id: &str,
        keep_dim: usize,
    ) -> Result<usize, StorageError>;
    fn get_embedding_index_meta(&self) -> Result<Option<EmbeddingIndexMeta>, StorageError>;
    fn set_embedding_index_meta(&self, meta: &EmbeddingIndexMeta) -> Result<(), StorageError>;
    fn search_chunks_lexical(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<RankedChunkHit>, StorageError>;
    fn search_chunks_vector(
        &self,
        query_vector: &[f32],
        expected_model_id: &str,
        limit: usize,
    ) -> Result<Vec<RankedChunkHit>, StorageError>;
}

pub trait ContextCardRepository: Send + Sync {
    fn save_context_card(&self, card: &ContextCard) -> Result<(), StorageError>;
    fn list_context_cards(&self, meeting_id: &MeetingId) -> Result<Vec<ContextCard>, StorageError>;
    fn dismiss_context_card(&self, card_id: &CardId) -> Result<(), StorageError>;
    fn pin_context_card(&self, card_id: &CardId, pinned: bool)
        -> Result<ContextCard, StorageError>;
}
