use crate::errors::StorageError;
use crate::ids::{MeetingId, ShorthandBlockId, SourceId};
use crate::knowledge::{DocumentChunk, KnowledgeSource, RankedChunkHit};
use crate::meeting::{CaptureMode, Meeting, MeetingSearchHit, MeetingSummary, TranscriptSegment};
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

    fn get_meeting(&self, meeting_id: &MeetingId) -> Result<Meeting, StorageError>;

    fn list_meetings(&self, limit: usize) -> Result<Vec<MeetingSummary>, StorageError>;

    fn delete_meeting_audio(&self, meeting_id: &MeetingId) -> Result<Meeting, StorageError>;

    fn delete_meeting(
        &self,
        meeting_id: &MeetingId,
        delete_audio: bool,
    ) -> Result<(), StorageError>;

    fn append_segment(&self, segment: &TranscriptSegment) -> Result<(), StorageError>;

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
    fn list_sources(&self) -> Result<Vec<KnowledgeSource>, StorageError>;
    fn remove_source(&self, source_id: &SourceId) -> Result<(), StorageError>;
    fn upsert_chunks(
        &self,
        source_id: &SourceId,
        chunks: &[DocumentChunk],
    ) -> Result<usize, StorageError>;
    fn search_chunks_lexical(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<RankedChunkHit>, StorageError>;
}
