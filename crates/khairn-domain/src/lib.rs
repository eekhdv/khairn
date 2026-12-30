#![forbid(unsafe_code)]

pub mod errors;
pub mod ids;
pub mod knowledge;
pub mod meeting;
pub mod notes;
pub mod ports;
pub mod settings;

pub use errors::{
    AudioError, DomainError, InferenceError, NotesError, RagError, StorageError, SttError,
};
pub use ids::{
    CardId, ChunkId, CitationId, EnhancedBlockId, MeetingId, SegmentId, ShorthandBlockId, SourceId,
};
pub use knowledge::{
    verify_grounded_citations, Citation, CitationOwnerKind, CitationSourceKind, ContextCard,
    DocumentChunk, EmbeddingIndexMeta, IndexingStatus, KnowledgeSource, Modality, QaAnswer,
    QaScope, RankedChunkHit,
};
pub use meeting::{
    AudioLevels, CaptureMode, Meeting, MeetingSearchHit, MeetingState, MeetingSummary, Speaker,
    TranscriptSegment,
};
pub use notes::{DiffOp, DiffOpKind, EnhancedBlock, ShorthandBlock};
pub use ports::{
    AudioCapturePort, AudioFrame, ContextCardRepository, EmbeddingEngine, InferencePriority,
    KnowledgeStore, LlmEngine, LlmRequest, LlmResponse, MeetingRepository, SettingsRepository,
    StreamingSttSession, SttEngine,
};
pub use settings::{
    default_stt_language, normalize_stt_language, HardwareProfile, HardwareProfileProbe,
    InstalledModel, ThemePreference, UserSettings,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_default_settings_when_constructed_then_audio_is_retained_by_default() {
        let settings = UserSettings::default();
        assert!(settings.retain_audio_by_default);
        assert_eq!(settings.theme, ThemePreference::System);
        assert_eq!(settings.active_profile, HardwareProfile::Balanced);
        assert_eq!(settings.loopback_endpoint, None);
    }

    #[test]
    fn given_blank_identifier_when_parsed_then_returns_empty_identifier_error() {
        assert_eq!(
            MeetingId::try_from_str("   "),
            Err(DomainError::EmptyIdentifier("MeetingId"))
        );
        assert_eq!(
            ShorthandBlockId::try_from_str(""),
            Err(DomainError::EmptyIdentifier("ShorthandBlockId"))
        );
    }

    #[test]
    fn given_modality_roundtrip_when_serialized_for_db_then_preserves_image_and_slide() {
        for modality in [Modality::Text, Modality::Image, Modality::Slide] {
            assert_eq!(Modality::from_db(modality.as_str()), modality);
        }
    }
}
