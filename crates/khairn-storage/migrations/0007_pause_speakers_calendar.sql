ALTER TABLE meetings ADD COLUMN is_paused INTEGER NOT NULL DEFAULT 0;
ALTER TABLE meetings ADD COLUMN active_duration_ms INTEGER;
ALTER TABLE meetings ADD COLUMN calendar_event_uid TEXT;
ALTER TABLE meetings ADD COLUMN calendar_attendees_json TEXT NOT NULL DEFAULT '[]';

ALTER TABLE transcript_segments ADD COLUMN speaker_id TEXT;

CREATE TABLE IF NOT EXISTS meeting_speakers (
    meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
    speaker_id TEXT NOT NULL,
    label TEXT NOT NULL,
    PRIMARY KEY (meeting_id, speaker_id)
);

ALTER TABLE app_settings ADD COLUMN calendar_enabled INTEGER NOT NULL DEFAULT 0;
ALTER TABLE app_settings ADD COLUMN calendar_auto_title INTEGER NOT NULL DEFAULT 1;
ALTER TABLE app_settings ADD COLUMN calendar_sources_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE app_settings ADD COLUMN diarization_enabled INTEGER NOT NULL DEFAULT 1;
