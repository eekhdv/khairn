use khairn_domain::{CaptureMode, MeetingRepository, Speaker};
use khairn_storage::StorageDb;
use khairn_stt::StreamingSegmentTracker;

#[test]
fn given_dual_channel_streaming_events_when_committed_then_persists_only_final_segments_per_speaker(
) {
    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open_in_memory failed");
    };
    let Ok(meeting) = db.create_meeting(
        "Weekly Sync",
        CaptureMode::Dual,
        1_766_770_800_000,
        "balanced",
        None,
    ) else {
        panic!("create_meeting failed");
    };

    let mut self_tracker = StreamingSegmentTracker::new(Speaker::SelfUser, 0);
    let mut remote_tracker = StreamingSegmentTracker::new(Speaker::RemoteParticipants, 1_000);

    let word = |text: &str, start: f32, end: f32| tinyasr::Word {
        text: text.to_owned(),
        start,
        end,
        join: false,
    };

    // Partials stay in memory (never written to SQLite).
    let p_self = self_tracker.apply_events(
        &meeting.id,
        vec![tinyasr::Event::Partial {
            open: vec![word("Let's", 0.1, 0.4)],
            tail: vec![],
        }],
    );
    let p_remote = remote_tracker.apply_events(
        &meeting.id,
        vec![tinyasr::Event::Partial {
            open: vec![word("Sounds", 0.2, 0.5)],
            tail: vec![],
        }],
    );
    assert_eq!(p_self.len(), 1);
    assert_eq!(p_remote.len(), 1);
    assert!(!p_self[0].is_final);
    assert!(!p_remote[0].is_final);
    assert_ne!(p_self[0].id, p_remote[0].id);

    // Committing finalizes both with the exact same SegmentIds and persists only finals.
    let c_self = self_tracker.apply_events(
        &meeting.id,
        vec![tinyasr::Event::Commit(vec![
            word("Let's", 0.1, 0.4),
            word("ship.", 0.5, 0.8),
        ])],
    );
    assert_eq!(c_self.len(), 1);
    assert!(c_self[0].is_final);
    assert_eq!(c_self[0].id, p_self[0].id);
    assert!(db.append_segment(&c_self[0]).is_ok());

    // Simulate Stop while remote still has an open partial: finalize_open closes it cleanly.
    let c_remote = remote_tracker.finalize_open(&meeting.id);
    assert!(c_remote.is_some());
    if let Some(seg) = c_remote {
        assert!(seg.is_final);
        assert_eq!(seg.id, p_remote[0].id);
        assert_eq!(seg.speaker, Speaker::RemoteParticipants);
        assert!(db.append_segment(&seg).is_ok());
    }

    let Ok(stored) = db.list_segments(&meeting.id) else {
        panic!("list_segments failed");
    };
    assert_eq!(stored.len(), 2);
    assert!(stored.iter().all(|s| s.is_final));
    assert_eq!(stored[0].speaker, Speaker::SelfUser);
    assert_eq!(stored[0].text, "Let's ship.");
    assert_eq!(stored[1].speaker, Speaker::RemoteParticipants);
    assert_eq!(stored[1].text, "Sounds");
    assert!(self_tracker.finalize_open(&meeting.id).is_none());
    assert!(remote_tracker.finalize_open(&meeting.id).is_none());
}
