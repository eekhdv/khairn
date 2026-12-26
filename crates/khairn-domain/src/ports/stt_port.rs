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
}
