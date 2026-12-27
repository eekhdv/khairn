use anyhow::Result;
use khairn_audio::WavReplayAudioAdapter;
use khairn_domain::{
    AudioCapturePort, CaptureMode, LlmEngine, MeetingRepository, ShorthandBlock, ShorthandBlockId,
    SttEngine,
};
use khairn_inference::{MockLlmEngine, OllamaLoopbackAdapter};
use khairn_notes::{export_meeting_markdown, synthesize_meeting_notes};
use khairn_storage::StorageDb;
use khairn_stt::MockSttEngine;

pub fn run(endpoint: Option<&str>, model: Option<&str>) -> Result<()> {
    let db = StorageDb::open_in_memory()?;
    let meeting = db.create_meeting(
        "Khairn Replay Demo",
        CaptureMode::Replay,
        1_766_770_800_000,
        "balanced",
        None,
    )?;

    let mut audio = WavReplayAudioAdapter::synthetic_demo();
    let stt = MockSttEngine::new();
    let llm: Box<dyn LlmEngine> = match endpoint {
        Some(url) => {
            let tag = model.unwrap_or("gemma4:e4b");
            Box::new(OllamaLoopbackAdapter::new(url, tag, "embeddinggemma", 384)?)
        }
        None => Box::new(MockLlmEngine::new()),
    };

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
    let enhanced_blocks = synthesize_meeting_notes(
        std::slice::from_ref(&shorthand),
        &segments,
        &[],
        llm.as_ref(),
        || false,
        1_766_770_810_000,
    )?;
    for block in &enhanced_blocks {
        db.save_enhanced_block(block)?;
    }

    let stopped = db.stop_meeting(&meeting.id, 1_766_770_815_000)?;
    let md = export_meeting_markdown(&stopped, &[shorthand], &enhanced_blocks, &segments, &[]);
    println!("{md}");
    Ok(())
}
