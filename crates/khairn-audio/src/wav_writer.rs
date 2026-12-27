use std::collections::VecDeque;
use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use khairn_domain::{AudioError, AudioFrame, MeetingId, Speaker};

/// Maximum buffered skew between Left (`SelfUser`) and Right (`RemoteParticipants`) channels
/// before padding the lagging side with silence (~300ms at 16 kHz).
const MAX_CHANNEL_SKEW_SAMPLES: usize = 4_800;

/// Validates a `MeetingId` for safe filename use and builds `<recordings_dir>/<meeting_id>.wav`.
///
/// Rejects path separators, `..`, and any character outside `[A-Za-z0-9_-]`.
pub fn safe_recording_path(
    recordings_dir: &Path,
    meeting_id: &MeetingId,
) -> Result<PathBuf, AudioError> {
    let raw = meeting_id.as_str();
    if raw.is_empty()
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(AudioError::InvalidFixture(format!(
            "unsafe meeting id for recording path: {raw}"
        )));
    }
    Ok(recordings_dir.join(format!("{raw}.wav")))
}

/// Streams dual-channel 16-bit PCM audio frames into a time-aligned RIFF/WAVE stereo file
/// (left channel = `SelfUser`, right channel = `RemoteParticipants`).
#[derive(Debug)]
pub struct WavRecordingWriter {
    file: File,
    sample_rate_hz: u32,
    data_bytes: u32,
    left_queue: VecDeque<i16>,
    right_queue: VecDeque<i16>,
}

impl WavRecordingWriter {
    /// Creates a new stereo 16-bit PCM WAV file with a placeholder 44-byte header.
    pub fn create(path: &Path, sample_rate_hz: u32) -> Result<Self, AudioError> {
        if sample_rate_hz == 0 {
            return Err(AudioError::InvalidFixture(
                "sample rate must be non-zero".to_owned(),
            ));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                AudioError::InvalidFixture(format!("create recordings dir: {err}"))
            })?;
        }
        let mut file = File::create(path)
            .map_err(|err| AudioError::InvalidFixture(format!("create wav file: {err}")))?;
        write_wav_header(&mut file, sample_rate_hz, 0)?;
        Ok(Self {
            file,
            sample_rate_hz,
            data_bytes: 0,
            left_queue: VecDeque::new(),
            right_queue: VecDeque::new(),
        })
    }

    /// Queues a single speaker frame and writes time-aligned stereo `[L, R]` sample pairs.
    pub fn write_frame(&mut self, frame: &AudioFrame) -> Result<(), AudioError> {
        let target_queue = match frame.speaker {
            Speaker::SelfUser => &mut self.left_queue,
            Speaker::RemoteParticipants => &mut self.right_queue,
        };
        target_queue.reserve(frame.samples.len());
        for sample in &frame.samples {
            let clamped = sample.clamp(-1.0, 1.0);
            let s16 = (clamped * f32::from(i16::MAX)) as i16;
            target_queue.push_back(s16);
        }
        self.flush_aligned(MAX_CHANNEL_SKEW_SAMPLES)
    }

    fn flush_aligned(&mut self, max_skew_samples: usize) -> Result<(), AudioError> {
        let paired = self.left_queue.len().min(self.right_queue.len());
        let mut extra_left = 0usize;
        let mut extra_right = 0usize;

        if self.left_queue.len().saturating_sub(paired) > max_skew_samples {
            extra_left = self.left_queue.len() - paired - max_skew_samples;
        } else if self.right_queue.len().saturating_sub(paired) > max_skew_samples {
            extra_right = self.right_queue.len() - paired - max_skew_samples;
        }

        let total_pairs = paired + extra_left + extra_right;
        if total_pairs == 0 {
            return Ok(());
        }

        let mut buf = Vec::with_capacity(total_pairs.saturating_mul(4));
        for _ in 0..paired {
            let left = self.left_queue.pop_front().unwrap_or(0);
            let right = self.right_queue.pop_front().unwrap_or(0);
            buf.extend_from_slice(&left.to_le_bytes());
            buf.extend_from_slice(&right.to_le_bytes());
        }
        for _ in 0..extra_left {
            let left = self.left_queue.pop_front().unwrap_or(0);
            buf.extend_from_slice(&left.to_le_bytes());
            buf.extend_from_slice(&0i16.to_le_bytes());
        }
        for _ in 0..extra_right {
            let right = self.right_queue.pop_front().unwrap_or(0);
            buf.extend_from_slice(&0i16.to_le_bytes());
            buf.extend_from_slice(&right.to_le_bytes());
        }

        self.file
            .write_all(&buf)
            .map_err(|err| AudioError::InvalidFixture(format!("write wav samples: {err}")))?;
        self.data_bytes = self
            .data_bytes
            .saturating_add(u32::try_from(buf.len()).unwrap_or(u32::MAX));
        Ok(())
    }

    /// Flushes remaining queued samples, seeks back to byte 0, and patches exact WAV lengths.
    pub fn finish(mut self) -> Result<(), AudioError> {
        self.flush_aligned(0)?;
        self.file
            .seek(SeekFrom::Start(0))
            .map_err(|err| AudioError::InvalidFixture(format!("seek wav header: {err}")))?;
        write_wav_header(&mut self.file, self.sample_rate_hz, self.data_bytes)?;
        self.file
            .flush()
            .map_err(|err| AudioError::InvalidFixture(format!("flush wav file: {err}")))?;
        Ok(())
    }
}

fn write_wav_header(
    file: &mut File,
    sample_rate_hz: u32,
    data_bytes: u32,
) -> Result<(), AudioError> {
    let channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let block_align: u16 = channels * (bits_per_sample / 8);
    let byte_rate: u32 = sample_rate_hz.saturating_mul(u32::from(block_align));
    let riff_size: u32 = data_bytes.saturating_add(36);

    let mut header = Vec::with_capacity(44);
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&riff_size.to_le_bytes());
    header.extend_from_slice(b"WAVE");
    header.extend_from_slice(b"fmt ");
    header.extend_from_slice(&16u32.to_le_bytes());
    header.extend_from_slice(&1u16.to_le_bytes()); // PCM
    header.extend_from_slice(&channels.to_le_bytes());
    header.extend_from_slice(&sample_rate_hz.to_le_bytes());
    header.extend_from_slice(&byte_rate.to_le_bytes());
    header.extend_from_slice(&block_align.to_le_bytes());
    header.extend_from_slice(&bits_per_sample.to_le_bytes());
    header.extend_from_slice(b"data");
    header.extend_from_slice(&data_bytes.to_le_bytes());

    file.write_all(&header)
        .map_err(|err| AudioError::InvalidFixture(format!("write wav header: {err}")))
}

#[cfg(test)]
mod tests {
    use khairn_domain::AudioCapturePort;

    use crate::WavReplayAudioAdapter;

    use super::*;

    #[test]
    fn given_traversal_meeting_id_when_building_recording_path_then_rejects() {
        let dir = Path::new("/tmp/khairn-recordings");
        for bad in ["../etc/passwd", "foo/bar", "a\\b", "..", "id with spaces"] {
            let id = MeetingId::try_from_str(bad).unwrap_or_default();
            assert!(
                matches!(
                    safe_recording_path(dir, &id),
                    Err(AudioError::InvalidFixture(_))
                ),
                "expected rejection for {bad}"
            );
        }
        let ok_id = MeetingId::try_from_str("meeting_123-abc").unwrap_or_default();
        assert_eq!(
            safe_recording_path(dir, &ok_id),
            Ok(PathBuf::from("/tmp/khairn-recordings/meeting_123-abc.wav"))
        );
    }

    #[test]
    fn given_simultaneous_speaker_frames_when_written_then_interleaves_at_realtime_length() {
        let unique = format!("khairn_wav_aligned_{}.wav", std::process::id());
        let path = std::env::temp_dir().join(unique);
        let Ok(mut writer) = WavRecordingWriter::create(&path, 16_000) else {
            panic!("create writer failed");
        };
        let self_frame = AudioFrame {
            speaker: Speaker::SelfUser,
            sample_rate_hz: 16_000,
            start_ms: 0,
            samples: vec![0.5, 0.5, -0.5, -0.5],
        };
        let remote_frame = AudioFrame {
            speaker: Speaker::RemoteParticipants,
            sample_rate_hz: 16_000,
            start_ms: 0,
            samples: vec![0.25, -0.25, 0.25, -0.25],
        };
        assert!(writer.write_frame(&self_frame).is_ok());
        assert!(writer.write_frame(&remote_frame).is_ok());
        assert!(writer.finish().is_ok());

        let Ok(bytes) = std::fs::read(&path) else {
            panic!("read wav failed");
        };
        let _ = std::fs::remove_file(&path);

        // 44-byte header + 4 stereo frames * 4 bytes = 60 bytes (NOT 76 bytes!).
        assert_eq!(bytes.len(), 44 + 16);
        let data_len = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]);
        assert_eq!(data_len, 16);

        let first_left = i16::from_le_bytes([bytes[44], bytes[45]]);
        let first_right = i16::from_le_bytes([bytes[46], bytes[47]]);
        assert!(first_left > 10_000);
        assert!(first_right > 4_000);
    }

    #[test]
    fn given_stereo_frames_when_written_and_reloaded_then_preserves_speaker_channels() {
        let unique = format!("khairn_wav_rt_{}.wav", std::process::id());
        let path = std::env::temp_dir().join(unique);
        let mut writer = match WavRecordingWriter::create(&path, 16_000) {
            Ok(w) => w,
            Err(err) => panic!("create writer failed: {err}"),
        };
        let self_frame = AudioFrame {
            speaker: Speaker::SelfUser,
            sample_rate_hz: 16_000,
            start_ms: 0,
            samples: vec![0.5, 0.5, -0.5, -0.5],
        };
        let remote_frame = AudioFrame {
            speaker: Speaker::RemoteParticipants,
            sample_rate_hz: 16_000,
            start_ms: 0,
            samples: vec![0.25, -0.25, 0.25, -0.25],
        };
        assert!(writer.write_frame(&self_frame).is_ok());
        assert!(writer.write_frame(&remote_frame).is_ok());
        assert!(writer.finish().is_ok());

        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(err) => panic!("read wav failed: {err}"),
        };
        let _ = std::fs::remove_file(&path);

        let mut replay = match WavReplayAudioAdapter::from_pcm16_wav_bytes(&bytes) {
            Ok(r) => r,
            Err(err) => panic!("parse stereo wav failed: {err}"),
        };

        let first = replay.next_frame();
        let second = replay.next_frame();
        assert!(matches!(
            first,
            Ok(Some(f)) if f.speaker == Speaker::SelfUser && f.samples.len() == 4
        ));
        assert!(matches!(
            second,
            Ok(Some(f)) if f.speaker == Speaker::RemoteParticipants && f.samples.len() == 4
        ));
    }

    #[test]
    fn given_mic_only_frames_exceeding_skew_then_flushes_immediately_with_silent_right_channel() {
        let unique = format!("khairn_wav_miconly_{}.wav", std::process::id());
        let path = std::env::temp_dir().join(unique);
        let Ok(mut writer) = WavRecordingWriter::create(&path, 16_000) else {
            panic!("create writer failed");
        };
        let mic_frame = AudioFrame {
            speaker: Speaker::SelfUser,
            sample_rate_hz: 16_000,
            start_ms: 0,
            samples: vec![0.3; MAX_CHANNEL_SKEW_SAMPLES + 100],
        };
        assert!(writer.write_frame(&mic_frame).is_ok());
        assert_eq!(writer.data_bytes, 400);
        assert!(writer.finish().is_ok());
        let _ = std::fs::remove_file(&path);
    }
}
