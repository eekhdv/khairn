use crate::errors::SttError;
use crate::ids::MeetingId;
use crate::meeting::{Speaker, TranscriptSegment};
use crate::ports::AudioFrame;

/// Stateful per-speaker streaming speech-to-text session.
///
/// Intentionally has no `Send` bound so adapters borrowing `!Send` local sessions
/// (such as `tinyasr::Session`) can run directly on the dedicated STT worker thread.
pub trait StreamingSttSession {
    fn push_frame(
        &mut self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
    ) -> Result<Vec<TranscriptSegment>, SttError>;

    /// Updates optional vocabulary/context biasing hints (meeting title or prior lines).
    fn set_prompt(&mut self, _prompt: Option<&str>) {}

    /// Flushes and finalizes any remaining in-flight partial utterance.
    fn finish(&mut self, meeting_id: &MeetingId) -> Result<Vec<TranscriptSegment>, SttError>;
}

pub trait SttEngine: Send + Sync {
    fn engine_id(&self) -> &str {
        "stt"
    }

    fn transcribe_frame(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
    ) -> Result<Option<TranscriptSegment>, SttError>;

    /// Transcribes a frame with optional preceding transcript text as decoding context.
    fn transcribe_frame_with_prompt(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
        _prompt: Option<&str>,
    ) -> Result<Option<TranscriptSegment>, SttError> {
        self.transcribe_frame(meeting_id, frame)
    }

    /// Starts a stateful streaming session for one speaker channel when supported.
    fn start_streaming_session<'a>(
        &'a self,
        _speaker: Speaker,
    ) -> Result<Option<Box<dyn StreamingSttSession + 'a>>, SttError> {
        Ok(None)
    }
}
