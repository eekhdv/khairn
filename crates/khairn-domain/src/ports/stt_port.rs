use crate::errors::SttError;
use crate::ids::MeetingId;
use crate::meeting::TranscriptSegment;
use crate::ports::AudioFrame;

pub trait SttEngine: Send + Sync {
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
}
