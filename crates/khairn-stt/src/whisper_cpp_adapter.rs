use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

use khairn_domain::{AudioFrame, MeetingId, SegmentId, SttEngine, SttError, TranscriptSegment};

/// Cleans raw `whisper.cpp` stdout and drops blank/silence placeholders.
pub fn parse_whisper_stdout(raw: &str) -> Option<String> {
    let normalized = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return None;
    }
    let upper = normalized.to_ascii_uppercase();
    if upper == "[BLANK_AUDIO]" || upper == "(SILENCE)" || upper == "[SILENCE]" {
        return None;
    }
    Some(normalized)
}

/// Local `whisper.cpp` subprocess STT engine (zero network, explicit argv execution).
#[derive(Debug, Clone)]
pub struct WhisperCppEngine {
    binary_path: PathBuf,
    model_path: PathBuf,
}

impl WhisperCppEngine {
    /// Validates that both local binary and local GGML model exist on disk.
    pub fn new(binary_path: PathBuf, model_path: PathBuf) -> Result<Self, SttError> {
        if !binary_path.is_file() {
            return Err(SttError::Unavailable(format!(
                "whisper.cpp binary not found: {}",
                binary_path.display()
            )));
        }
        if !model_path.is_file() {
            return Err(SttError::Unavailable(format!(
                "whisper.cpp model not found: {}",
                model_path.display()
            )));
        }
        Ok(Self {
            binary_path,
            model_path,
        })
    }
}

fn write_mono_pcm16_wav(
    file: &mut tempfile::NamedTempFile,
    frame: &AudioFrame,
) -> Result<(), SttError> {
    let data_bytes = u32::try_from(frame.samples.len().saturating_mul(2)).unwrap_or(u32::MAX);
    let byte_rate = frame.sample_rate_hz.saturating_mul(2);
    let mut bytes = Vec::with_capacity(44 + frame.samples.len().saturating_mul(2));
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&data_bytes.saturating_add(36).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&frame.sample_rate_hz.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in &frame.samples {
        let s16 = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        bytes.extend_from_slice(&s16.to_le_bytes());
    }
    file.write_all(&bytes)
        .map_err(|err| SttError::Failed(format!("write temp wav: {err}")))
}

impl SttEngine for WhisperCppEngine {
    #[tracing::instrument(skip(self, frame), fields(meeting_id = %meeting_id, speaker = frame.speaker.as_str()))]
    fn transcribe_frame(
        &self,
        meeting_id: &MeetingId,
        frame: &AudioFrame,
    ) -> Result<Option<TranscriptSegment>, SttError> {
        let mut temp_wav = tempfile::Builder::new()
            .suffix(".wav")
            .tempfile()
            .map_err(|err| SttError::Failed(format!("create temp wav: {err}")))?;
        write_mono_pcm16_wav(&mut temp_wav, frame)?;

        let output = Command::new(&self.binary_path)
            .arg("-m")
            .arg(&self.model_path)
            .arg("-f")
            .arg(temp_wav.path())
            .args(["--no-timestamps", "-nt", "-np"])
            .output()
            .map_err(|err| SttError::Failed(format!("spawn whisper.cpp: {err}")))?;

        if !output.status.success() {
            return Err(SttError::Failed(format!(
                "whisper.cpp exited with status {}",
                output.status
            )));
        }

        let stdout = String::from_utf8(output.stdout)
            .map_err(|err| SttError::Failed(format!("decode whisper.cpp stdout: {err}")))?;
        let Some(text) = parse_whisper_stdout(&stdout) else {
            return Ok(None);
        };

        let duration_ms = if frame.sample_rate_hz > 0 {
            i64::try_from(frame.samples.len() as u64 * 1000 / u64::from(frame.sample_rate_hz))
                .unwrap_or(0)
        } else {
            0
        };

        Ok(Some(TranscriptSegment {
            id: SegmentId::new(),
            meeting_id: meeting_id.clone(),
            speaker: frame.speaker,
            text,
            start_ms: frame.start_ms,
            end_ms: frame.start_ms.saturating_add(duration_ms),
            is_final: true,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_blank_audio_markers_when_parsed_then_returns_none() {
        assert_eq!(parse_whisper_stdout("  [BLANK_AUDIO]  \n"), None);
        assert_eq!(parse_whisper_stdout("(silence)\n"), None);
        assert_eq!(parse_whisper_stdout("   "), None);
    }

    #[test]
    fn given_multiline_transcript_when_parsed_then_normalizes_whitespace() {
        assert_eq!(
            parse_whisper_stdout("  Keep audio   local \n and calm.  "),
            Some("Keep audio local and calm.".to_owned())
        );
    }

    #[test]
    fn given_missing_model_path_when_constructed_then_returns_unavailable() {
        let res = WhisperCppEngine::new(
            PathBuf::from("/nonexistent/whisper-cli"),
            PathBuf::from("/nonexistent/ggml-base.bin"),
        );
        assert!(matches!(res, Err(SttError::Unavailable(_))));
    }
}
