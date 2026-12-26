use anyhow::Result;
use khairn_audio::WavReplayAudioAdapter;
use khairn_domain::{
    AudioCapturePort, CaptureMode, MeetingRepository, ShorthandBlock, ShorthandBlockId, SttEngine,
};
use khairn_inference::MockLlmEngine;
use khairn_notes::{export_meeting_markdown, synthesize_enhanced_block};
use khairn_storage::StorageDb;
use khairn_stt::MockSttEngine;

pub fn run() -> Result<()> {
    let db = StorageDb::open_in_memory()?;
    let meeting = db.create_meeting(
        "Khairn Phase 1 Replay Demo",
        CaptureMode::Replay,
        1_766_770_800_000,
        "balanced",
        None,
    )?;

    let mut audio = WavReplayAudioAdapter::synthetic_demo();
    let stt = MockSttEngine::new();
    let llm = MockLlmEngine::new();

    while let Some(frame) = audio.next_frame()? {
        if let Some(segment) = stt.transcribe_frame(&meeting.id, &frame)? {
            db.append_segment(&segment)?;
        }
    }

    let shorthand = ShorthandBlock {
        id: ShorthandBlockId::new(),
        meeting_id: meeting.id.clone(),
        order_index: 0,
        text: "launch date & sqlite migration".to_owned(),
        created_at_ms: 1_766_770_805_000,
        updated_at_ms: 1_766_770_805_000,
    };
    db.upsert_shorthand(&shorthand)?;

    let segments = db.list_segments(&meeting.id)?;
    let enhanced = synthesize_enhanced_block(&shorthand, &segments, &llm, 1, 1_766_770_810_000)?;
    db.save_enhanced_block(&enhanced)?;

    let stopped = db.stop_meeting(&meeting.id, 1_766_770_815_000)?;
    let md = export_meeting_markdown(&stopped, &[shorthand], &[enhanced], &[]);
    println!("{md}");
    Ok(())
}
