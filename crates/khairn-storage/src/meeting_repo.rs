use khairn_domain::{
    CaptureMode, DiffOp, EnhancedBlock, EnhancedBlockId, Meeting, MeetingId, MeetingRepository,
    MeetingSearchHit, MeetingSpeaker, MeetingState, MeetingSummary, RecordingTrigger, SegmentId,
    ShorthandBlock, ShorthandBlockId, Speaker, StorageError, TranscriptSegment,
};
use rusqlite::{params, OptionalExtension};

use crate::db::StorageDb;

fn parse_attendees_json(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

fn meeting_state_from_db(state_raw: &str, is_paused: i64) -> MeetingState {
    if state_raw == "recording" && is_paused != 0 {
        MeetingState::Paused
    } else {
        MeetingState::from_db(state_raw)
    }
}

impl StorageDb {
    /// Updates the local recording path for a meeting without exposing SQL to callers.
    pub fn set_meeting_audio_path(
        &self,
        meeting_id: &MeetingId,
        audio_path: Option<&str>,
    ) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE meetings SET audio_path = ?1 WHERE id = ?2",
                params![audio_path, meeting_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("set meeting audio path: {err}")))?;
            Ok(())
        })
    }

    /// Persists trigger origin (`manual` or `auto`) and detected call app name.
    pub fn set_meeting_trigger_metadata(
        &self,
        meeting_id: &MeetingId,
        trigger_source: RecordingTrigger,
        detected_app: Option<&str>,
    ) -> Result<(), StorageError> {
        let clean_app = detected_app.map(str::trim).filter(|s| !s.is_empty());
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE meetings SET trigger_source = ?1, detected_app = ?2 WHERE id = ?3",
                params![trigger_source.as_str(), clean_app, meeting_id.as_str()],
            )
            .map_err(|err| {
                StorageError::Database(format!("set meeting trigger metadata: {err}"))
            })?;
            Ok(())
        })
    }

    /// Deletes a meeting and all associated transcript, FTS, note, and card rows without leaving traces.
    pub fn discard_meeting_completely(&self, meeting_id: &MeetingId) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM transcript_segments_fts WHERE meeting_id = ?1",
                params![meeting_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("discard transcript fts: {err}")))?;
            conn.execute(
                "DELETE FROM meetings WHERE id = ?1",
                params![meeting_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("discard meeting: {err}")))?;
            Ok(())
        })
    }
}

impl MeetingRepository for StorageDb {
    fn create_meeting(
        &self,
        title: &str,
        capture_mode: CaptureMode,
        started_at_ms: i64,
        profile_used: &str,
        audio_path: Option<&str>,
    ) -> Result<Meeting, StorageError> {
        let id = MeetingId::new();
        let clean_title = if title.trim().is_empty() {
            "Untitled Meeting".to_owned()
        } else {
            title.trim().to_owned()
        };

        let retain_audio = self.with_conn(|conn| {
            let retain: i64 = conn
                .query_row(
                    "SELECT retain_audio_by_default FROM app_settings WHERE id = 1",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(1);
            let stored_audio_path = if retain != 0 { audio_path } else { None };

            conn.execute(
                "INSERT INTO meetings
                 (id, title, state, capture_mode, started_at_ms, ended_at_ms, audio_retained, audio_path, profile_used)
                 VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, ?8)",
                params![
                    id.as_str(),
                    clean_title,
                    MeetingState::Recording.as_str(),
                    capture_mode.as_str(),
                    started_at_ms,
                    retain,
                    stored_audio_path,
                    profile_used,
                ],
            )
            .map_err(|err| StorageError::Database(format!("insert meeting: {err}")))?;

            conn.execute(
                "INSERT INTO note_documents (meeting_id, updated_at_ms) VALUES (?1, ?2)",
                params![id.as_str(), started_at_ms],
            )
            .map_err(|err| StorageError::Database(format!("insert note doc: {err}")))?;

            Ok((retain != 0, stored_audio_path.map(ToOwned::to_owned)))
        })?;

        Ok(Meeting {
            id,
            title: clean_title,
            state: MeetingState::Recording,
            capture_mode,
            started_at_ms,
            ended_at_ms: None,
            audio_retained: retain_audio.0,
            audio_path: retain_audio.1,
            profile_used: profile_used.to_owned(),
            summary: None,
            trigger_source: RecordingTrigger::Manual,
            detected_app: None,
            active_duration_ms: None,
            calendar_event_uid: None,
            calendar_attendees: Vec::new(),
        })
    }

    fn stop_meeting(
        &self,
        meeting_id: &MeetingId,
        ended_at_ms: i64,
    ) -> Result<Meeting, StorageError> {
        self.with_conn(|conn| {
            let affected = conn
                .execute(
                    "UPDATE meetings SET state = ?1, is_paused = 0, ended_at_ms = ?2 WHERE id = ?3",
                    params![
                        MeetingState::Stopped.as_str(),
                        ended_at_ms,
                        meeting_id.as_str()
                    ],
                )
                .map_err(|err| StorageError::Database(format!("stop meeting: {err}")))?;
            if affected == 0 {
                return Err(StorageError::NotFound(meeting_id.to_string()));
            }
            Ok(())
        })?;
        self.get_meeting(meeting_id)
    }

    fn set_meeting_paused(
        &self,
        meeting_id: &MeetingId,
        paused: bool,
        active_duration_ms: i64,
    ) -> Result<Meeting, StorageError> {
        let clamped_ms = active_duration_ms.max(0);
        self.with_conn(|conn| {
            let affected = conn
                .execute(
                    "UPDATE meetings
                     SET is_paused = ?1, active_duration_ms = ?2
                     WHERE id = ?3 AND state = 'recording'",
                    params![i64::from(paused), clamped_ms, meeting_id.as_str()],
                )
                .map_err(|err| StorageError::Database(format!("set meeting paused: {err}")))?;
            if affected == 0 {
                return Err(StorageError::NotFound(meeting_id.to_string()));
            }
            Ok(())
        })?;
        self.get_meeting(meeting_id)
    }

    fn set_meeting_active_duration(
        &self,
        meeting_id: &MeetingId,
        active_duration_ms: i64,
    ) -> Result<(), StorageError> {
        let clamped_ms = active_duration_ms.max(0);
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE meetings SET active_duration_ms = ?1 WHERE id = ?2",
                params![clamped_ms, meeting_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("set meeting active duration: {err}")))?;
            Ok(())
        })
    }

    fn set_meeting_calendar_context(
        &self,
        meeting_id: &MeetingId,
        event_uid: Option<&str>,
        attendees: &[String],
    ) -> Result<(), StorageError> {
        let clean_uid = event_uid.map(str::trim).filter(|s| !s.is_empty());
        let attendees_json = serde_json::to_string(attendees)
            .map_err(|err| StorageError::Database(format!("serialize attendees: {err}")))?;
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE meetings
                 SET calendar_event_uid = ?1, calendar_attendees_json = ?2
                 WHERE id = ?3",
                params![clean_uid, attendees_json, meeting_id.as_str()],
            )
            .map_err(|err| {
                StorageError::Database(format!("set meeting calendar context: {err}"))
            })?;
            Ok(())
        })
    }

    fn upsert_meeting_speaker(
        &self,
        meeting_id: &MeetingId,
        speaker_id: &str,
        label: &str,
    ) -> Result<MeetingSpeaker, StorageError> {
        let clean_id = speaker_id.trim();
        let clean_label = label.trim();
        if clean_id.is_empty() || clean_label.is_empty() {
            return Err(StorageError::Database(
                "Speaker ID and label must not be empty.".to_owned(),
            ));
        }
        let persisted_label = self.with_conn(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO meeting_speakers (meeting_id, speaker_id, label)
                 VALUES (?1, ?2, ?3)",
                params![meeting_id.as_str(), clean_id, clean_label],
            )
            .map_err(|err| StorageError::Database(format!("upsert meeting speaker: {err}")))?;
            let existing: String = conn
                .query_row(
                    "SELECT label FROM meeting_speakers WHERE meeting_id = ?1 AND speaker_id = ?2",
                    params![meeting_id.as_str(), clean_id],
                    |row| row.get(0),
                )
                .map_err(|err| StorageError::Database(format!("read meeting speaker: {err}")))?;
            Ok(existing)
        })?;
        Ok(MeetingSpeaker {
            meeting_id: meeting_id.clone(),
            speaker_id: clean_id.to_owned(),
            label: persisted_label,
        })
    }

    fn rename_meeting_speaker(
        &self,
        meeting_id: &MeetingId,
        speaker_id: &str,
        label: &str,
    ) -> Result<Vec<MeetingSpeaker>, StorageError> {
        let clean_id = speaker_id.trim();
        let clean_label = label.trim();
        if clean_id.is_empty() || clean_label.is_empty() {
            return Err(StorageError::Database(
                "Speaker ID and label must not be empty.".to_owned(),
            ));
        }
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO meeting_speakers (meeting_id, speaker_id, label)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(meeting_id, speaker_id) DO UPDATE SET label = excluded.label",
                params![meeting_id.as_str(), clean_id, clean_label],
            )
            .map_err(|err| StorageError::Database(format!("rename meeting speaker: {err}")))?;
            Ok(())
        })?;
        self.list_meeting_speakers(meeting_id)
    }

    fn list_meeting_speakers(
        &self,
        meeting_id: &MeetingId,
    ) -> Result<Vec<MeetingSpeaker>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT meeting_id, speaker_id, label
                     FROM meeting_speakers
                     WHERE meeting_id = ?1
                     ORDER BY speaker_id ASC",
                )
                .map_err(|err| StorageError::Database(format!("prepare list speakers: {err}")))?;
            let rows = stmt
                .query_map(params![meeting_id.as_str()], |row| {
                    let mid_raw: String = row.get(0)?;
                    let speaker_id: String = row.get(1)?;
                    let label: String = row.get(2)?;
                    Ok(MeetingSpeaker {
                        meeting_id: MeetingId::try_from_str(&mid_raw).unwrap_or_default(),
                        speaker_id,
                        label,
                    })
                })
                .map_err(|err| StorageError::Database(format!("query list speakers: {err}")))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map meeting speaker: {err}")))
        })
    }

    fn promote_draft_meeting_to_recording(
        &self,
        meeting_id: &MeetingId,
        title: &str,
        capture_mode: CaptureMode,
        started_at_ms: i64,
        profile_used: &str,
    ) -> Result<Meeting, StorageError> {
        let existing = self.get_meeting(meeting_id)?;
        if existing.state != MeetingState::Stopped {
            return Err(StorageError::Database(
                "Only a stopped draft meeting can be promoted to recording.".to_owned(),
            ));
        }
        if existing.audio_path.is_some() {
            return Err(StorageError::Database(
                "Cannot promote a meeting that already has a saved audio recording.".to_owned(),
            ));
        }
        let segments = self.list_segments(meeting_id)?;
        if !segments.is_empty() {
            return Err(StorageError::Database(
                "Cannot promote a meeting that already has transcript segments.".to_owned(),
            ));
        }
        let clean_title = if title.trim().is_empty() {
            existing.title
        } else {
            title.trim().to_owned()
        };
        self.with_conn(|conn| {
            let retain: i64 = conn
                .query_row(
                    "SELECT retain_audio_by_default FROM app_settings WHERE id = 1",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(1);
            conn.execute(
                "UPDATE meetings
                 SET title = ?1,
                     state = ?2,
                     is_paused = 0,
                     active_duration_ms = NULL,
                     capture_mode = ?3,
                     started_at_ms = ?4,
                     ended_at_ms = NULL,
                     audio_retained = ?5,
                     profile_used = ?6
                 WHERE id = ?7",
                params![
                    clean_title,
                    MeetingState::Recording.as_str(),
                    capture_mode.as_str(),
                    started_at_ms,
                    retain,
                    profile_used,
                    meeting_id.as_str(),
                ],
            )
            .map_err(|err| StorageError::Database(format!("promote draft meeting: {err}")))?;
            Ok(())
        })?;
        self.get_meeting(meeting_id)
    }

    fn rename_meeting(&self, meeting_id: &MeetingId, title: &str) -> Result<Meeting, StorageError> {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(StorageError::Database(
                "Meeting title must not be empty.".to_owned(),
            ));
        }
        self.with_conn(|conn| {
            let affected = conn
                .execute(
                    "UPDATE meetings SET title = ?1 WHERE id = ?2",
                    params![trimmed, meeting_id.as_str()],
                )
                .map_err(|err| StorageError::Database(format!("rename meeting: {err}")))?;
            if affected == 0 {
                return Err(StorageError::NotFound(meeting_id.to_string()));
            }
            Ok(())
        })?;
        self.get_meeting(meeting_id)
    }

    fn set_meeting_summary(
        &self,
        meeting_id: &MeetingId,
        summary: &str,
    ) -> Result<Meeting, StorageError> {
        let trimmed = summary.trim();
        let value = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self.with_conn(|conn| {
            let affected = conn
                .execute(
                    "UPDATE meetings SET summary = ?1 WHERE id = ?2",
                    params![value, meeting_id.as_str()],
                )
                .map_err(|err| StorageError::Database(format!("set meeting summary: {err}")))?;
            if affected == 0 {
                return Err(StorageError::NotFound(meeting_id.to_string()));
            }
            Ok(())
        })?;
        self.get_meeting(meeting_id)
    }

    fn get_meeting(&self, meeting_id: &MeetingId) -> Result<Meeting, StorageError> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT id, title, state, capture_mode, started_at_ms, ended_at_ms,
                            audio_retained, audio_path, profile_used, summary,
                            trigger_source, detected_app, is_paused, active_duration_ms,
                            calendar_event_uid, calendar_attendees_json
                     FROM meetings WHERE id = ?1",
                    params![meeting_id.as_str()],
                    |row| {
                        let id_raw: String = row.get(0)?;
                        let title: String = row.get(1)?;
                        let state_raw: String = row.get(2)?;
                        let mode_raw: String = row.get(3)?;
                        let started_at_ms: i64 = row.get(4)?;
                        let ended_at_ms: Option<i64> = row.get(5)?;
                        let audio_retained: i64 = row.get(6)?;
                        let audio_path: Option<String> = row.get(7)?;
                        let profile_used: String = row.get(8)?;
                        let summary: Option<String> = row.get(9)?;
                        let trigger_raw: String = row.get(10)?;
                        let detected_app: Option<String> = row.get(11)?;
                        let is_paused: i64 = row.get(12)?;
                        let active_duration_ms: Option<i64> = row.get(13)?;
                        let calendar_event_uid: Option<String> = row.get(14)?;
                        let attendees_raw: String = row.get(15)?;
                        Ok(Meeting {
                            id: MeetingId::try_from_str(&id_raw).unwrap_or_default(),
                            title,
                            state: meeting_state_from_db(&state_raw, is_paused),
                            capture_mode: CaptureMode::from_db(&mode_raw),
                            started_at_ms,
                            ended_at_ms,
                            audio_retained: audio_retained != 0,
                            audio_path,
                            profile_used,
                            summary,
                            trigger_source: RecordingTrigger::from_db(&trigger_raw),
                            detected_app,
                            active_duration_ms,
                            calendar_event_uid,
                            calendar_attendees: parse_attendees_json(&attendees_raw),
                        })
                    },
                )
                .optional()
                .map_err(|err| StorageError::Database(format!("get meeting: {err}")))?;
            row.ok_or_else(|| StorageError::NotFound(meeting_id.to_string()))
        })
    }

    fn list_meetings(&self, limit: usize) -> Result<Vec<MeetingSummary>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT m.id, m.title, m.state, m.capture_mode, m.started_at_ms, m.ended_at_ms,
                            m.audio_retained,
                            (SELECT COUNT(*) FROM transcript_segments t WHERE t.meeting_id = m.id),
                            (SELECT COUNT(*) FROM shorthand_blocks s WHERE s.meeting_id = m.id),
                            m.summary, m.trigger_source, m.detected_app,
                            m.is_paused, m.active_duration_ms
                     FROM meetings m
                     ORDER BY m.started_at_ms DESC
                     LIMIT ?1",
                )
                .map_err(|err| StorageError::Database(format!("prepare list meetings: {err}")))?;

            let rows = stmt
                .query_map(params![limit as i64], |row| {
                    let id_raw: String = row.get(0)?;
                    let title: String = row.get(1)?;
                    let state_raw: String = row.get(2)?;
                    let mode_raw: String = row.get(3)?;
                    let started_at_ms: i64 = row.get(4)?;
                    let ended_at_ms: Option<i64> = row.get(5)?;
                    let audio_retained: i64 = row.get(6)?;
                    let seg_count: i64 = row.get(7)?;
                    let sh_count: i64 = row.get(8)?;
                    let summary: Option<String> = row.get(9)?;
                    let trigger_raw: String = row.get(10)?;
                    let detected_app: Option<String> = row.get(11)?;
                    let is_paused: i64 = row.get(12)?;
                    let active_duration_ms: Option<i64> = row.get(13)?;
                    Ok(MeetingSummary {
                        id: MeetingId::try_from_str(&id_raw).unwrap_or_default(),
                        title,
                        state: meeting_state_from_db(&state_raw, is_paused),
                        capture_mode: CaptureMode::from_db(&mode_raw),
                        started_at_ms,
                        ended_at_ms,
                        audio_retained: audio_retained != 0,
                        segment_count: seg_count.max(0) as u64,
                        shorthand_count: sh_count.max(0) as u64,
                        summary,
                        trigger_source: RecordingTrigger::from_db(&trigger_raw),
                        detected_app,
                        active_duration_ms,
                    })
                })
                .map_err(|err| StorageError::Database(format!("query list meetings: {err}")))?;

            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map meeting summary: {err}")))
        })
    }

    fn delete_meeting_audio(&self, meeting_id: &MeetingId) -> Result<Meeting, StorageError> {
        let existing = self.get_meeting(meeting_id)?;
        if let Some(ref path_str) = existing.audio_path {
            remove_recording_safely(self.recordings_dir(), path_str)?;
        }
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE meetings SET audio_retained = 0, audio_path = NULL WHERE id = ?1",
                params![meeting_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("clear meeting audio flags: {err}")))?;
            Ok(())
        })?;
        self.get_meeting(meeting_id)
    }

    fn delete_meeting(
        &self,
        meeting_id: &MeetingId,
        delete_audio: bool,
    ) -> Result<(), StorageError> {
        let existing = self.get_meeting(meeting_id)?;
        if delete_audio {
            if let Some(ref path_str) = existing.audio_path {
                remove_recording_safely(self.recordings_dir(), path_str)?;
            }
        }
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM transcript_segments_fts WHERE meeting_id = ?1",
                params![meeting_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("delete transcript fts: {err}")))?;
            conn.execute(
                "DELETE FROM meetings WHERE id = ?1",
                params![meeting_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("delete meeting: {err}")))?;
            Ok(())
        })
    }

    fn append_segment(&self, segment: &TranscriptSegment) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO transcript_segments
                 (id, meeting_id, speaker, speaker_id, text, start_ms, end_ms, is_final)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    segment.id.as_str(),
                    segment.meeting_id.as_str(),
                    segment.speaker.as_str(),
                    segment.speaker_id.as_deref(),
                    segment.text,
                    segment.start_ms,
                    segment.end_ms,
                    i64::from(segment.is_final),
                ],
            )
            .map_err(|err| StorageError::Database(format!("insert segment: {err}")))?;

            conn.execute(
                "DELETE FROM transcript_segments_fts WHERE segment_id = ?1",
                params![segment.id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("refresh segment fts: {err}")))?;

            conn.execute(
                "INSERT INTO transcript_segments_fts (segment_id, meeting_id, text)
                 VALUES (?1, ?2, ?3)",
                params![
                    segment.id.as_str(),
                    segment.meeting_id.as_str(),
                    segment.text
                ],
            )
            .map_err(|err| StorageError::Database(format!("insert segment fts: {err}")))?;
            Ok(())
        })
    }

    fn update_segment_speaker(
        &self,
        segment_id: &SegmentId,
        speaker_id: &str,
    ) -> Result<(), StorageError> {
        let clean_id = speaker_id.trim();
        if clean_id.is_empty() {
            return Err(StorageError::Database(
                "Speaker ID must not be empty.".to_owned(),
            ));
        }
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE transcript_segments SET speaker_id = ?1 WHERE id = ?2",
                params![clean_id, segment_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("update segment speaker: {err}")))?;
            Ok(())
        })
    }

    fn list_segments(
        &self,
        meeting_id: &MeetingId,
    ) -> Result<Vec<TranscriptSegment>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT ts.id, ts.meeting_id, ts.speaker, ts.text, ts.start_ms, ts.end_ms,
                            ts.is_final, ts.speaker_id, ms.label
                     FROM transcript_segments ts
                     LEFT JOIN meeting_speakers ms
                       ON ms.meeting_id = ts.meeting_id AND ms.speaker_id = ts.speaker_id
                     WHERE ts.meeting_id = ?1
                     ORDER BY ts.start_ms ASC",
                )
                .map_err(|err| StorageError::Database(format!("prepare list segments: {err}")))?;

            let rows = stmt
                .query_map(params![meeting_id.as_str()], |row| {
                    let id_raw: String = row.get(0)?;
                    let mid_raw: String = row.get(1)?;
                    let speaker_raw: String = row.get(2)?;
                    let text: String = row.get(3)?;
                    let start_ms: i64 = row.get(4)?;
                    let end_ms: i64 = row.get(5)?;
                    let is_final: i64 = row.get(6)?;
                    let speaker_id: Option<String> = row.get(7)?;
                    let speaker_label: Option<String> = row.get(8)?;
                    let speaker = Speaker::from_db(&speaker_raw);
                    let resolved_label = if speaker == Speaker::SelfUser {
                        Some("You".to_owned())
                    } else {
                        speaker_label
                    };
                    Ok(TranscriptSegment {
                        id: SegmentId::try_from_str(&id_raw).unwrap_or_default(),
                        meeting_id: MeetingId::try_from_str(&mid_raw).unwrap_or_default(),
                        speaker,
                        text,
                        start_ms,
                        end_ms,
                        is_final: is_final != 0,
                        speaker_id,
                        speaker_label: resolved_label,
                    })
                })
                .map_err(|err| StorageError::Database(format!("query list segments: {err}")))?;

            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map segment: {err}")))
        })
    }

    fn upsert_shorthand(&self, block: &ShorthandBlock) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO shorthand_blocks
                 (id, meeting_id, order_index, text, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                   order_index = excluded.order_index,
                   text = excluded.text,
                   updated_at_ms = excluded.updated_at_ms",
                params![
                    block.id.as_str(),
                    block.meeting_id.as_str(),
                    block.order_index,
                    block.text,
                    block.created_at_ms,
                    block.updated_at_ms,
                ],
            )
            .map_err(|err| StorageError::Database(format!("upsert shorthand: {err}")))?;
            Ok(())
        })
    }

    fn delete_shorthand(
        &self,
        meeting_id: &MeetingId,
        block_id: &ShorthandBlockId,
    ) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM shorthand_blocks WHERE meeting_id = ?1 AND id = ?2",
                params![meeting_id.as_str(), block_id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("delete shorthand: {err}")))?;
            Ok(())
        })
    }

    fn list_shorthand(&self, meeting_id: &MeetingId) -> Result<Vec<ShorthandBlock>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, meeting_id, order_index, text, created_at_ms, updated_at_ms
                     FROM shorthand_blocks
                     WHERE meeting_id = ?1
                     ORDER BY order_index ASC",
                )
                .map_err(|err| StorageError::Database(format!("prepare list shorthand: {err}")))?;

            let rows = stmt
                .query_map(params![meeting_id.as_str()], |row| {
                    let id_raw: String = row.get(0)?;
                    let mid_raw: String = row.get(1)?;
                    Ok(ShorthandBlock {
                        id: ShorthandBlockId::try_from_str(&id_raw).unwrap_or_default(),
                        meeting_id: MeetingId::try_from_str(&mid_raw).unwrap_or_default(),
                        order_index: row.get(2)?,
                        text: row.get(3)?,
                        created_at_ms: row.get(4)?,
                        updated_at_ms: row.get(5)?,
                    })
                })
                .map_err(|err| StorageError::Database(format!("query list shorthand: {err}")))?;

            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map shorthand: {err}")))
        })
    }

    fn save_enhanced_block(&self, block: &EnhancedBlock) -> Result<(), StorageError> {
        let diff_ops_json = serde_json::to_string(&block.diff_ops)
            .map_err(|err| StorageError::Database(format!("serialize diff_ops: {err}")))?;
        let seg_ids_json = serde_json::to_string(&block.source_segment_ids)
            .map_err(|err| StorageError::Database(format!("serialize segment ids: {err}")))?;

        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO enhanced_blocks
                 (id, shorthand_block_id, meeting_id, revision, content, diff_ops_json,
                  source_segment_ids_json, model_id, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    block.id.as_str(),
                    block.shorthand_block_id.as_str(),
                    block.meeting_id.as_str(),
                    i64::from(block.revision),
                    block.content,
                    diff_ops_json,
                    seg_ids_json,
                    block.model_id,
                    block.created_at_ms,
                ],
            )
            .map_err(|err| StorageError::Database(format!("save enhanced block: {err}")))?;
            Ok(())
        })
    }

    fn list_enhanced_blocks(
        &self,
        meeting_id: &MeetingId,
    ) -> Result<Vec<EnhancedBlock>, StorageError> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, shorthand_block_id, meeting_id, revision, content,
                            diff_ops_json, source_segment_ids_json, model_id, created_at_ms
                     FROM enhanced_blocks
                     WHERE meeting_id = ?1
                     ORDER BY created_at_ms ASC",
                )
                .map_err(|err| StorageError::Database(format!("prepare list enhanced: {err}")))?;

            let rows = stmt
                .query_map(params![meeting_id.as_str()], |row| {
                    let id_raw: String = row.get(0)?;
                    let sh_raw: String = row.get(1)?;
                    let mid_raw: String = row.get(2)?;
                    let rev: i64 = row.get(3)?;
                    let content: String = row.get(4)?;
                    let diff_json: String = row.get(5)?;
                    let seg_json: String = row.get(6)?;
                    let model_id: String = row.get(7)?;
                    let created_at_ms: i64 = row.get(8)?;

                    let diff_ops: Vec<DiffOp> =
                        serde_json::from_str(&diff_json).unwrap_or_default();
                    let source_segment_ids: Vec<SegmentId> =
                        serde_json::from_str(&seg_json).unwrap_or_default();

                    Ok(EnhancedBlock {
                        id: EnhancedBlockId::try_from_str(&id_raw).unwrap_or_default(),
                        shorthand_block_id: ShorthandBlockId::try_from_str(&sh_raw)
                            .unwrap_or_default(),
                        meeting_id: MeetingId::try_from_str(&mid_raw).unwrap_or_default(),
                        revision: rev.max(0) as u32,
                        content,
                        diff_ops,
                        source_segment_ids,
                        model_id,
                        created_at_ms,
                    })
                })
                .map_err(|err| StorageError::Database(format!("query list enhanced: {err}")))?;

            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map enhanced block: {err}")))
        })
    }

    fn search_history(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<MeetingSearchHit>, StorageError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let safe_query = trimmed
            .split_whitespace()
            .map(|token| format!("\"{}\"", token.replace('"', "")))
            .collect::<Vec<_>>()
            .join(" ");

        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT m.id, m.title, f.text, m.started_at_ms
                     FROM transcript_segments_fts f
                     INNER JOIN meetings m ON m.id = f.meeting_id
                     WHERE transcript_segments_fts MATCH ?1
                     ORDER BY rank
                     LIMIT ?2",
                )
                .map_err(|err| StorageError::Database(format!("prepare history search: {err}")))?;

            let rows = stmt
                .query_map(params![safe_query, limit as i64], |row| {
                    let mid_raw: String = row.get(0)?;
                    let title: String = row.get(1)?;
                    let snippet: String = row.get(2)?;
                    let matched_at_ms: i64 = row.get(3)?;
                    Ok(MeetingSearchHit {
                        meeting_id: MeetingId::try_from_str(&mid_raw).unwrap_or_default(),
                        title,
                        snippet,
                        matched_at_ms,
                        source: "transcript".to_owned(),
                    })
                })
                .map_err(|err| StorageError::Database(format!("run history search: {err}")))?;

            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| StorageError::Database(format!("map history hit: {err}")))
        })
    }
}

fn remove_recording_safely(
    recordings_dir: Option<&std::path::Path>,
    audio_path: &str,
) -> Result<(), StorageError> {
    let target = std::path::Path::new(audio_path);
    if !target.exists() {
        return Ok(());
    }
    if let Some(root) = recordings_dir {
        let canonical_root = root
            .canonicalize()
            .map_err(|err| StorageError::Io(format!("canonicalize recordings dir: {err}")))?;
        let canonical_target = target
            .canonicalize()
            .map_err(|err| StorageError::Io(format!("canonicalize audio path: {err}")))?;
        if !canonical_target.starts_with(&canonical_root) {
            return Err(StorageError::Io(
                "refusing to delete audio path outside recordings directory".to_owned(),
            ));
        }
        std::fs::remove_file(canonical_target)
            .map_err(|err| StorageError::Io(format!("remove audio file: {err}")))?;
    } else {
        std::fs::remove_file(target)
            .map_err(|err| StorageError::Io(format!("remove audio file: {err}")))?;
    }
    Ok(())
}
