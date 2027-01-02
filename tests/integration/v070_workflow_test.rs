use std::collections::HashMap;
use std::f32::consts::PI;

use khairn_audio::{
    remove_staged_recording_safely, safe_staging_recording_path, WavRecordingWriter,
    WavReplayAudioAdapter,
};
use khairn_domain::{
    AudioFrame, CaptureMode, InferenceError, LlmEngine, LlmRequest, LlmResponse, MeetingRepository,
    MeetingState, SegmentId, Speaker, TranscriptSegment,
};
use khairn_inference::parse_loopback_target;
use khairn_notes::{export_meeting_markdown, synthesize_meeting_summary};
use khairn_rag::{decode_http_calendar_body, load_ics_path_events, parse_ics_calendar_events};
use khairn_storage::StorageDb;
use khairn_stt::{MockSpeakerEmbeddingExtractor, OnlineSpeakerClusterer};

struct CapturePromptLlm(std::sync::Mutex<String>);

impl LlmEngine for CapturePromptLlm {
    fn model_id(&self) -> &str {
        "capture-llm"
    }

    fn generate(&self, request: &LlmRequest) -> Result<LlmResponse, InferenceError> {
        if let Ok(mut guard) = self.0.lock() {
            *guard = request.user_prompt.clone();
        }
        Ok(LlmResponse {
            text: "Summary mentioning participants cleanly.".to_owned(),
            model_id: self.model_id().to_owned(),
        })
    }
}

fn tone(freq_hz: f32, samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|i| (2.0 * PI * freq_hz * i as f32 / 16_000.0).sin() * 0.45)
        .collect()
}

#[test]
fn given_paused_recording_when_resumed_or_discarded_then_splices_wav_and_tracks_active_duration() {
    let Ok(tmp) = tempfile::tempdir() else {
        panic!("tempdir failed");
    };
    let staging = tmp.path().join("staging");
    assert!(std::fs::create_dir_all(&staging).is_ok());

    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let Ok(meeting) = db.create_meeting("Pause Sync", CaptureMode::Dual, 1_000, "balanced", None)
    else {
        panic!("create meeting failed");
    };

    let Ok(staged_wav) = safe_staging_recording_path(&staging, &meeting.id) else {
        panic!("staging path failed");
    };
    let Ok(mut writer) = WavRecordingWriter::create(&staged_wav, 16_000) else {
        panic!("create wav writer failed");
    };
    let f1 = AudioFrame {
        speaker: Speaker::SelfUser,
        sample_rate_hz: 16_000,
        start_ms: 0,
        samples: tone(240.0, 160),
    };
    let f2 = AudioFrame {
        speaker: Speaker::RemoteParticipants,
        sample_rate_hz: 16_000,
        start_ms: 10,
        samples: tone(440.0, 160),
    };
    assert!(writer.write_frame(&f1).is_ok());
    assert!(writer.flush_segment_boundary().is_ok());

    let paused = db.set_meeting_paused(&meeting.id, true, 12_500);
    assert!(matches!(
        paused,
        Ok(ref m) if m.state == MeetingState::Paused && m.active_duration_ms == Some(12_500)
    ));

    let resumed = db.set_meeting_paused(&meeting.id, false, 12_500);
    assert!(matches!(resumed, Ok(ref m) if m.state == MeetingState::Recording));

    assert!(writer.write_frame(&f2).is_ok());
    assert!(writer.finish().is_ok());
    let Ok(wav_bytes) = std::fs::read(&staged_wav) else {
        panic!("read wav failed");
    };
    assert_eq!(wav_bytes.len(), 44 + 320 * 4);
    assert!(WavReplayAudioAdapter::from_pcm16_wav_bytes(&wav_bytes).is_ok());

    // Zero-trace discard from Paused state removes both staged WAV and DB row.
    assert!(db.set_meeting_paused(&meeting.id, true, 20_000).is_ok());
    assert!(remove_staged_recording_safely(&staging, &staged_wav).is_ok());
    assert!(db.discard_meeting_completely(&meeting.id).is_ok());
    assert!(!staged_wav.exists());
    assert!(db.get_meeting(&meeting.id).is_err());
}

#[test]
fn given_local_ics_and_remote_caldav_when_parsed_then_enforces_zero_cloud_and_persists_context() {
    assert!(parse_loopback_target("https://caldav.icloud.com/calendar.ics").is_err());
    assert!(parse_loopback_target("http://127.0.0.1:5232/cal.ics").is_ok());

    let ics = concat!(
        "BEGIN:VCALENDAR\r\n",
        "VERSION:2.0\r\n",
        "BEGIN:VTIMEZONE\r\n",
        "TZID:Europe/Berlin\r\n",
        "BEGIN:STANDARD\r\n",
        "TZOFFSETTO:+0100\r\n",
        "END:STANDARD\r\n",
        "END:VTIMEZONE\r\n",
        "BEGIN:VEVENT\r\n",
        "UID:allday-skip\r\n",
        "SUMMARY:Company Holiday\r\n",
        "DTSTART;VALUE=DATE:20261231\r\n",
        "END:VEVENT\r\n",
        "BEGIN:VEVENT\r\n",
        "UID:weekly-sync\r\n",
        "SUMMARY:Roadmap Planning\r\n",
        "DTSTART;TZID=Europe/Berlin:20261224T100000\r\n",
        "DURATION:PT45M\r\n",
        "RRULE:FREQ=WEEKLY;INTERVAL=1;COUNT=4\r\n",
        "EXDATE;TZID=Europe/Berlin:20261231T100000\r\n",
        "ATTENDEE;CN=Alex Mercer:mailto:alex@example.com\r\n",
        "ATTENDEE;CN=Sam Rivera:mailto:sam@example.com\r\n",
        "END:VEVENT\r\n",
        "END:VCALENDAR\r\n",
    );

    // 2026-12-30T00:00:00Z .. 2027-01-10T00:00:00Z
    let win_start = 1_798_588_800_000i64;
    let win_end = 1_799_539_200_000i64;
    let events = parse_ics_calendar_events(ics, "Work", win_start, win_end);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].title, "Roadmap Planning");
    assert_eq!(events[0].attendees, vec!["Alex Mercer", "Sam Rivera"]);

    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let Ok(meeting) = db.create_meeting(
        &events[0].title,
        CaptureMode::Dual,
        events[0].start_ms,
        "balanced",
        None,
    ) else {
        panic!("create meeting failed");
    };
    assert!(db
        .set_meeting_calendar_context(&meeting.id, Some(&events[0].uid), &events[0].attendees)
        .is_ok());
    let loaded = db.get_meeting(&meeting.id);
    assert!(matches!(
        loaded,
        Ok(ref m) if m.calendar_event_uid.as_deref() == Some(&events[0].uid)
            && m.calendar_attendees == vec!["Alex Mercer", "Sam Rivera"]
    ));
}

#[test]
fn given_two_remote_speakers_when_diarized_and_renamed_then_flows_into_summary_and_markdown() {
    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let Ok(meeting) = db.create_meeting("Group Call", CaptureMode::Dual, 0, "balanced", None)
    else {
        panic!("create meeting failed");
    };

    let extractor = MockSpeakerEmbeddingExtractor;
    let mut clusterer = OnlineSpeakerClusterer::default();

    let spk1 = clusterer.assign_utterance(&tone(180.0, 16_000), 1_000, 2_500, &extractor);
    let spk2 = clusterer.assign_utterance(&tone(1_900.0, 16_000), 3_000, 4_500, &extractor);
    let (Some(a), Some(b)) = (spk1, spk2) else {
        panic!("expected two remote speaker clusters");
    };
    assert_eq!(a.label, "Speaker 1");
    assert_eq!(b.label, "Speaker 2");

    assert!(db
        .upsert_meeting_speaker(&meeting.id, &a.speaker_id, &a.label)
        .is_ok());
    assert!(db
        .upsert_meeting_speaker(&meeting.id, &b.speaker_id, &b.label)
        .is_ok());

    let segments_to_save = vec![
        TranscriptSegment {
            id: SegmentId::new(),
            meeting_id: meeting.id.clone(),
            speaker: Speaker::SelfUser,
            text: "Thanks everyone for joining the New Year release check.".to_owned(),
            start_ms: 0,
            end_ms: 900,
            is_final: true,
            speaker_id: None,
            speaker_label: Some("You".to_owned()),
        },
        TranscriptSegment {
            id: SegmentId::new(),
            meeting_id: meeting.id.clone(),
            speaker: Speaker::RemoteParticipants,
            text: "I will finish packaging the Linux build before noon.".to_owned(),
            start_ms: 1_000,
            end_ms: 2_500,
            is_final: true,
            speaker_id: Some(a.speaker_id.clone()),
            speaker_label: Some(a.label.clone()),
        },
        TranscriptSegment {
            id: SegmentId::new(),
            meeting_id: meeting.id.clone(),
            speaker: Speaker::RemoteParticipants,
            text: "Great, I can test the Mac installer right after.".to_owned(),
            start_ms: 3_000,
            end_ms: 4_500,
            is_final: true,
            speaker_id: Some(b.speaker_id.clone()),
            speaker_label: Some(b.label.clone()),
        },
    ];
    for seg in &segments_to_save {
        assert!(db.append_segment(seg).is_ok());
    }

    assert!(db
        .rename_meeting_speaker(&meeting.id, &a.speaker_id, "Alex")
        .is_ok());
    let Ok(hydrated) = db.list_segments(&meeting.id) else {
        panic!("list segments failed");
    };
    let overrides = HashMap::new();
    assert_eq!(hydrated[0].resolved_speaker_label(&overrides), "You");
    assert_eq!(hydrated[1].resolved_speaker_label(&overrides), "Alex");
    assert_eq!(hydrated[2].resolved_speaker_label(&overrides), "Speaker 2");

    let llm = CapturePromptLlm(std::sync::Mutex::new(String::new()));
    assert!(synthesize_meeting_summary(&meeting.title, &hydrated, &[], &llm).is_ok());
    let captured_prompt = llm.0.lock().map(|g| g.clone()).unwrap_or_default();
    assert!(captured_prompt.contains("Alex:"));
    assert!(captured_prompt.contains("You:"));
    assert!(captured_prompt.contains("Speaker 2:"));

    let md = export_meeting_markdown(&meeting, &[], &[], &hydrated, &[]);
    assert!(md.contains("] Alex**:"));
    assert!(md.contains("] You**:"));
    assert!(md.contains("] Speaker 2**:"));
}

#[test]
fn given_loopback_tcp_chunked_and_caldav_207_when_fetched_then_parses_events() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    let ics = concat!(
        "BEGIN:VCALENDAR\r\n",
        "VERSION:2.0\r\n",
        "BEGIN:VEVENT\r\n",
        "UID:loop-chunked\r\n",
        "SUMMARY:Loopback Chunked Sync\r\n",
        "DTSTART:20261231T100000Z\r\n",
        "DTEND:20261231T103000Z\r\n",
        "END:VEVENT\r\n",
        "END:VCALENDAR\r\n",
    );
    let split = 48usize;
    let p1 = &ics[..split];
    let p2 = &ics[split..];
    let chunked_resp = format!(
        "HTTP/1.1 200\r\nTransfer-Encoding: chunked\r\nContent-Type: text/calendar\r\n\r\n{:x}\r\n{p1}\r\n{:x}\r\n{p2}\r\n0\r\n\r\n",
        p1.len(),
        p2.len()
    );
    let xml = concat!(
        "<D:multistatus xmlns:D=\"DAV:\" xmlns:C=\"urn:ietf:params:xml:ns:caldav\">",
        "<D:response><D:propstat><D:prop>",
        "<C:calendar-data>BEGIN:VCALENDAR&#13;&#10;VERSION:2.0&#13;&#10;BEGIN:VEVENT&#13;&#10;",
        "UID:loop-207&#13;&#10;SUMMARY:CalDAV &amp; Sync&#13;&#10;",
        "DTSTART:20261231T110000Z&#13;&#10;DTEND:20261231T114500Z&#13;&#10;",
        "END:VEVENT&#13;&#10;END:VCALENDAR</C:calendar-data>",
        "</D:prop></D:propstat></D:response></D:multistatus>",
    );
    let caldav_resp =
        format!("HTTP/1.1 207 Multi-Status\r\nContent-Type: application/xml\r\n\r\n{xml}");

    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        panic!("bind loopback listener");
    };
    let Ok(addr) = listener.local_addr() else {
        panic!("listener local_addr");
    };
    let server = thread::spawn(move || {
        for resp in [chunked_resp, caldav_resp] {
            if let Ok((mut sock, _)) = listener.accept() {
                let mut req_buf = [0u8; 512];
                let _ = sock.read(&mut req_buf);
                let _ = sock.write_all(resp.as_bytes());
                let _ = sock.flush();
            }
        }
    });

    // 2026-12-31T00:00:00Z .. 2027-01-01T00:00:00Z
    let win_start = 1_798_675_200_000i64;
    let win_end = 1_798_761_600_000i64;
    let mut found = Vec::new();
    for path in ["/chunked.ics", "/caldav/"] {
        let Ok(mut stream) = TcpStream::connect(addr) else {
            panic!("connect loopback");
        };
        let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
        assert!(stream.write_all(req.as_bytes()).is_ok());
        let mut raw = Vec::new();
        assert!(stream.read_to_end(&mut raw).is_ok());
        let Ok(body) = decode_http_calendar_body(&raw) else {
            panic!("decode loopback response failed");
        };
        found.extend(parse_ics_calendar_events(
            &body, "Loopback", win_start, win_end,
        ));
    }
    let _ = server.join();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].title, "Loopback Chunked Sync");
    assert_eq!(found[1].title, "CalDAV & Sync");
}

#[cfg(unix)]
#[test]
fn given_ics_folder_with_internal_and_external_symlinks_then_loads_internal_only() {
    use std::os::unix::fs::symlink;

    let Ok(root) = tempfile::tempdir() else {
        panic!("root tempdir");
    };
    let Ok(outside) = tempfile::tempdir() else {
        panic!("outside tempdir");
    };
    let sub = root.path().join("calendars");
    assert!(std::fs::create_dir_all(&sub).is_ok());
    let inside_ics = sub.join("internal.ics");
    assert!(std::fs::write(
        &inside_ics,
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:in-1\r\nSUMMARY:Internal Event\r\nDTSTART:20261231T100000Z\r\nDTEND:20261231T103000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
    .is_ok());
    assert!(symlink(&inside_ics, root.path().join("alias.ics")).is_ok());

    let ext_ics = outside.path().join("secret.ics");
    assert!(std::fs::write(
        &ext_ics,
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:ext-1\r\nSUMMARY:External Event\r\nDTSTART:20261231T100000Z\r\nDTEND:20261231T103000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
    .is_ok());
    assert!(symlink(&ext_ics, root.path().join("escape.ics")).is_ok());

    let Ok(root_str) = root.path().to_str().ok_or(()) else {
        panic!("non-utf8 tempdir");
    };
    let Ok(events) = load_ics_path_events(root_str, "Local", 1_798_675_200_000, 1_798_761_600_000)
    else {
        panic!("load_ics_path_events failed");
    };
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].uid, "in-1");
}

#[test]
fn given_async_speaker_update_after_segment_commit_then_summary_and_export_reflect_final_label() {
    let Ok(db) = StorageDb::open_in_memory() else {
        panic!("open db failed");
    };
    let Ok(meeting) = db.create_meeting("Async Speakers", CaptureMode::Dual, 0, "balanced", None)
    else {
        panic!("create meeting failed");
    };
    let seg_id = SegmentId::new();
    let initial = TranscriptSegment {
        id: seg_id.clone(),
        meeting_id: meeting.id.clone(),
        speaker: Speaker::RemoteParticipants,
        text: "I am finalizing the release checklist now and verifying the Linux and macOS builds before tagging.".to_owned(),
        start_ms: 500,
        end_ms: 2_000,
        is_final: true,
        speaker_id: None,
        speaker_label: None,
    };
    assert!(db.append_segment(&initial).is_ok());
    assert!(db
        .upsert_meeting_speaker(&meeting.id, "remote_1", "Speaker 1")
        .is_ok());
    assert!(db.update_segment_speaker(&seg_id, "remote_1").is_ok());
    assert!(db
        .rename_meeting_speaker(&meeting.id, "remote_1", "Maya")
        .is_ok());

    let Ok(hydrated) = db.list_segments(&meeting.id) else {
        panic!("list segments failed");
    };
    assert_eq!(hydrated[0].speaker_id.as_deref(), Some("remote_1"));
    assert_eq!(hydrated[0].speaker_label.as_deref(), Some("Maya"));

    let llm = CapturePromptLlm(std::sync::Mutex::new(String::new()));
    assert!(synthesize_meeting_summary(&meeting.title, &hydrated, &[], &llm).is_ok());
    let captured = llm.0.lock().map(|g| g.clone()).unwrap_or_default();
    assert!(captured.contains("Maya:"));
    let md = export_meeting_markdown(&meeting, &[], &[], &hydrated, &[]);
    assert!(md.contains("] Maya**:"));
}
