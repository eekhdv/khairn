#![forbid(unsafe_code)]

pub mod calendar;
pub mod errors;
pub mod ids;
pub mod knowledge;
pub mod meeting;
pub mod notes;
pub mod ports;
pub mod settings;

pub use calendar::{CalendarEvent, CalendarSourceConfig, CalendarSourceKind};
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
    AudioLevels, AutoRecordPhase, AutoRecordStatus, CaptureMode, DetectedCall, Meeting,
    MeetingSearchHit, MeetingSpeaker, MeetingState, MeetingSummary, RecordingTrigger, Speaker,
    TranscriptSegment,
};
pub use notes::{DiffOp, DiffOpKind, EnhancedBlock, ShorthandBlock};
pub use ports::{
    ActiveAudioClient, AudioCapturePort, AudioFrame, CallDetectorPort, ContextCardRepository,
    EmbeddingEngine, InferencePriority, KnowledgeStore, LlmEngine, LlmRequest, LlmResponse,
    MeetingRepository, SettingsRepository, StreamingSttSession, SttEngine,
};
pub use settings::{
    default_auto_record_mode, default_calendar_auto_title, default_diarization_enabled,
    default_follow_device_switches, default_grace_secs, default_open_quick_notes_on_record,
    default_stt_language, default_watched_apps, normalize_grace_period_secs,
    normalize_stt_language, AutoRecordMode, HardwareProfile, HardwareProfileProbe, InstalledModel,
    ThemePreference, UserSettings, WatchedAppRule,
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

    #[test]
    fn given_default_settings_when_inspected_then_auto_record_defaults_are_private_and_safe() {
        let settings = UserSettings::default();
        assert!(!settings.auto_record_enabled);
        assert_eq!(settings.auto_record_mode, AutoRecordMode::Ask);
        assert_eq!(settings.auto_record_grace_secs, 20);
        assert!(settings.follow_device_switches);
        assert!(settings.suppressed_apps.is_empty());

        let discord = settings.watched_apps.iter().find(|r| r.id == "discord");
        assert!(matches!(discord, Some(r) if !r.enabled && !r.is_custom));
        for id in ["zoom", "browser", "teams", "slack"] {
            let rule = settings.watched_apps.iter().find(|r| r.id == id);
            assert!(matches!(rule, Some(r) if r.enabled && !r.is_custom));
        }
        assert_eq!(normalize_grace_period_secs(0), 0);
        assert_eq!(normalize_grace_period_secs(15), 15);
        assert_eq!(normalize_grace_period_secs(20), 20);
        assert_eq!(normalize_grace_period_secs(30), 30);
        assert_eq!(normalize_grace_period_secs(42), 20);
    }

    #[test]
    fn given_recording_trigger_roundtrip_then_preserves_manual_and_auto() {
        assert_eq!(RecordingTrigger::default(), RecordingTrigger::Manual);
        assert_eq!(RecordingTrigger::from_db("auto"), RecordingTrigger::Auto);
        assert_eq!(
            RecordingTrigger::from_db("manual"),
            RecordingTrigger::Manual
        );
        assert_eq!(RecordingTrigger::Auto.as_str(), "auto");
        assert_eq!(AutoRecordMode::from_db("auto"), AutoRecordMode::Auto);
        assert_eq!(AutoRecordMode::from_db("ask"), AutoRecordMode::Ask);
    }
}
