use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

use khairn_domain::{MeetingId, MeetingRepository, MeetingSpeaker, TranscriptSegment};
use khairn_storage::StorageDb;
use khairn_stt::{
    discover_speaker_model, OnlineSpeakerClusterer, SpeakerEmbeddingExtractor,
    TractSpeakerEmbeddingExtractor,
};
use tauri::AppHandle;

use crate::events::{emit_meeting_speakers_changed, emit_transcript_segment};

pub const DIARIZER_QUEUE_CAPACITY: usize = 32;

pub enum DiarizerWorkerMsg {
    AssignSegment {
        segment: TranscriptSegment,
        remote_pcm: Vec<f32>,
    },
    PauseBoundary,
}

/// Processes queued speaker-diarization messages off the real-time STT worker thread.
pub fn process_diarizer_messages<FSeg, FSpk>(
    rx: mpsc::Receiver<DiarizerWorkerMsg>,
    meeting_id: &MeetingId,
    db: &StorageDb,
    extractor: &dyn SpeakerEmbeddingExtractor,
    mut on_segment_updated: FSeg,
    mut on_speakers_changed: FSpk,
) where
    FSeg: FnMut(TranscriptSegment),
    FSpk: FnMut(Vec<MeetingSpeaker>),
{
    let mut clusterer = OnlineSpeakerClusterer::default();
    let mut known_speaker_ids: HashSet<String> = db
        .list_meeting_speakers(meeting_id)
        .map(|list| list.into_iter().map(|s| s.speaker_id).collect())
        .unwrap_or_else(|err| {
            tracing::warn!("failed seeding known speakers in diarizer worker: {err}");
            HashSet::new()
        });

    while let Ok(msg) = rx.recv() {
        match msg {
            DiarizerWorkerMsg::PauseBoundary => {
                clusterer.reset_turn_context();
            }
            DiarizerWorkerMsg::AssignSegment {
                mut segment,
                remote_pcm,
            } => {
                let Some(assigned) = clusterer.assign_utterance(
                    &remote_pcm,
                    segment.start_ms,
                    segment.end_ms,
                    extractor,
                ) else {
                    continue;
                };

                let is_new_speaker = known_speaker_ids.insert(assigned.speaker_id.clone());
                let persisted_label = match db.upsert_meeting_speaker(
                    meeting_id,
                    &assigned.speaker_id,
                    &assigned.label,
                ) {
                    Ok(s) => s.label,
                    Err(err) => {
                        tracing::warn!("failed upserting meeting speaker: {err}");
                        assigned.label
                    }
                };
                if let Err(err) = db.update_segment_speaker(&segment.id, &assigned.speaker_id) {
                    tracing::warn!("failed updating segment speaker assignment: {err}");
                    continue;
                }
                segment.speaker_id = Some(assigned.speaker_id);
                segment.speaker_label = Some(persisted_label);
                on_segment_updated(segment);

                if is_new_speaker {
                    match db.list_meeting_speakers(meeting_id) {
                        Ok(all_speakers) => on_speakers_changed(all_speakers),
                        Err(err) => {
                            tracing::warn!("failed listing meeting speakers after insert: {err}");
                        }
                    }
                }
            }
        }
    }
}

/// Spawns a bounded background speaker-diarization worker when enabled and the ONNX model exists.
pub fn spawn_diarizer_worker(
    enabled: bool,
    models_dir: PathBuf,
    meeting_id: MeetingId,
    db: StorageDb,
    app: AppHandle,
) -> (
    Option<mpsc::SyncSender<DiarizerWorkerMsg>>,
    Option<thread::JoinHandle<()>>,
) {
    if !enabled {
        return (None, None);
    }
    let Some(model_path) = discover_speaker_model(&models_dir) else {
        return (None, None);
    };

    let (tx, rx) = mpsc::sync_channel::<DiarizerWorkerMsg>(DIARIZER_QUEUE_CAPACITY);
    let handle = thread::spawn(move || {
        let extractor = match TractSpeakerEmbeddingExtractor::load(&model_path) {
            Ok(ex) => ex,
            Err(err) => {
                tracing::warn!(
                    "speaker model could not be loaded; falling back to Remote label: {err}"
                );
                return;
            }
        };
        let app_seg = app.clone();
        let mid_seg = meeting_id.clone();
        let app_spk = app;
        let mid_spk = meeting_id.clone();
        process_diarizer_messages(
            rx,
            &meeting_id,
            &db,
            &extractor,
            move |seg| emit_transcript_segment(&app_seg, mid_seg.clone(), seg),
            move |speakers| emit_meeting_speakers_changed(&app_spk, mid_spk.clone(), speakers),
        );
    });
    (Some(tx), Some(handle))
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use khairn_domain::{CaptureMode, SegmentId, Speaker};
    use khairn_stt::MockSpeakerEmbeddingExtractor;

    use super::*;

    fn tone(freq_hz: f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|i| (2.0 * PI * freq_hz * i as f32 / 16_000.0).sin() * 0.5)
            .collect()
    }

    #[test]
    fn given_queued_remote_segments_when_channel_closes_then_drains_and_persists_speakers() {
        let Ok(db) = StorageDb::open_in_memory() else {
            panic!("open in-memory db");
        };
        let Ok(meeting) = db.create_meeting("Sync", CaptureMode::Dual, 0, "lite", None) else {
            panic!("create meeting");
        };
        let s1 = TranscriptSegment {
            id: SegmentId::try_from_str("seg-1").unwrap_or_default(),
            meeting_id: meeting.id.clone(),
            speaker: Speaker::RemoteParticipants,
            speaker_id: None,
            speaker_label: None,
            text: "First speaker line.".to_owned(),
            start_ms: 0,
            end_ms: 1_000,
            is_final: true,
        };
        let s2 = TranscriptSegment {
            id: SegmentId::try_from_str("seg-2").unwrap_or_default(),
            meeting_id: meeting.id.clone(),
            speaker: Speaker::RemoteParticipants,
            speaker_id: None,
            speaker_label: None,
            text: "Second speaker line.".to_owned(),
            start_ms: 1_500,
            end_ms: 2_500,
            is_final: true,
        };
        assert!(db.append_segment(&s1).is_ok());
        assert!(db.append_segment(&s2).is_ok());

        let (tx, rx) = mpsc::sync_channel::<DiarizerWorkerMsg>(DIARIZER_QUEUE_CAPACITY);
        assert!(tx
            .send(DiarizerWorkerMsg::AssignSegment {
                segment: s1,
                remote_pcm: tone(180.0, 16_000),
            })
            .is_ok());
        assert!(tx.send(DiarizerWorkerMsg::PauseBoundary).is_ok());
        assert!(tx
            .send(DiarizerWorkerMsg::AssignSegment {
                segment: s2,
                remote_pcm: tone(1_800.0, 16_000),
            })
            .is_ok());
        drop(tx);

        let mut updated_ids = Vec::new();
        let mut speaker_events = 0usize;
        process_diarizer_messages(
            rx,
            &meeting.id,
            &db,
            &MockSpeakerEmbeddingExtractor,
            |seg| updated_ids.push((seg.id.to_string(), seg.speaker_label)),
            |_| speaker_events += 1,
        );

        assert_eq!(speaker_events, 2);
        assert_eq!(updated_ids.len(), 2);
        let Ok(rows) = db.list_segments(&meeting.id) else {
            panic!("list segments");
        };
        assert_eq!(rows[0].speaker_label.as_deref(), Some("Speaker 1"));
        assert_eq!(rows[1].speaker_label.as_deref(), Some("Speaker 2"));
    }
}
