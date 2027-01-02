use khairn_audio::{
    match_watched_call, promote_staged_recording, remove_staged_recording_safely,
    safe_staging_recording_path, MockCallDetector,
};
use khairn_domain::{
    default_watched_apps, ActiveAudioClient, CallDetectorPort, CaptureMode, MeetingRepository,
    RecordingTrigger, SegmentId, Speaker, TranscriptSegment,
};
use khairn_storage::{KhairnPaths, StorageDb};

#[test]
fn given_mock_call_detector_and_staging_when_saved_and_discarded_then_matches_privacy_invariants() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("tempdir failed");
    };
    let paths = KhairnPaths::from_roots(
        &dir.path().join("data"),
        &dir.path().join("config"),
        &dir.path().join("cache"),
    );
    assert!(paths.ensure_dirs().is_ok());

    let Ok(db) = StorageDb::open_file_with_recordings_dir(&paths.db_path, &paths.recordings_dir)
    else {
        panic!("open db failed");
    };

    let rules = default_watched_apps();
    let detector = MockCallDetector::new(vec![ActiveAudioClient {
        pid: Some(11),
        bundle_or_app_id: "com.spotify.client".to_owned(),
        process_name: "Spotify".to_owned(),
        media_name: None,
        is_input_active: false,
        is_output_active: true,
    }]);
    assert_eq!(
        match_watched_call(&detector.active_clients(), &rules, &[], 9999),
        None
    );

    detector.set_clients(vec![ActiveAudioClient {
        pid: Some(22),
        bundle_or_app_id: "us.zoom.xos".to_owned(),
        process_name: "Zoom".to_owned(),
        media_name: None,
        is_input_active: true,
        is_output_active: true,
    }]);
    let detected = match_watched_call(&detector.active_clients(), &rules, &[], 9999);
    assert!(matches!(detected, Some(ref c) if c.app_id == "zoom" && c.app_label == "Zoom"));

    // Flow A: Save promotes staged WAV into recordings_dir and keeps History metadata.
    let Ok(saved_mtg) =
        db.create_meeting("Zoom · 14:00", CaptureMode::Dual, 1_000, "balanced", None)
    else {
        panic!("create saved meeting failed");
    };
    assert!(db
        .set_meeting_trigger_metadata(&saved_mtg.id, RecordingTrigger::Auto, Some("Zoom"))
        .is_ok());
    let Ok(staged_saved) = safe_staging_recording_path(&paths.staging_dir, &saved_mtg.id) else {
        panic!("staged path failed");
    };
    assert!(std::fs::write(&staged_saved, b"RIFFsaved").is_ok());
    let promoted = promote_staged_recording(&staged_saved, &paths.recordings_dir, &saved_mtg.id);
    assert!(matches!(promoted, Ok(ref p) if p.exists()));
    assert!(!staged_saved.exists());

    // Flow B: Discard deletes staged WAV, meeting row, segment, and FTS hit with zero trace.
    let Ok(drop_mtg) =
        db.create_meeting("Zoom · 15:00", CaptureMode::Dual, 2_000, "balanced", None)
    else {
        panic!("create discarded meeting failed");
    };
    let Ok(staged_drop) = safe_staging_recording_path(&paths.staging_dir, &drop_mtg.id) else {
        panic!("staged drop path failed");
    };
    assert!(std::fs::write(&staged_drop, b"RIFFdrop").is_ok());
    let seg = TranscriptSegment {
        id: SegmentId::new(),
        meeting_id: drop_mtg.id.clone(),
        speaker: Speaker::RemoteParticipants,
        text: "secret discarded sentence".to_owned(),
        start_ms: 0,
        end_ms: 500,
        is_final: true,
        speaker_id: None,
        speaker_label: None,
    };
    assert!(db.append_segment(&seg).is_ok());

    assert!(remove_staged_recording_safely(&paths.staging_dir, &staged_drop).is_ok());
    assert!(db.discard_meeting_completely(&drop_mtg.id).is_ok());

    assert!(!staged_drop.exists());
    assert!(matches!(
        db.search_history("secret discarded", 5),
        Ok(ref hits) if hits.is_empty()
    ));
    let listed = db.list_meetings(10);
    assert!(matches!(
        listed,
        Ok(ref list) if list.len() == 1 && list[0].id == saved_mtg.id && list[0].trigger_source == RecordingTrigger::Auto
    ));
}
