use crate::errors::AudioError;
use crate::meeting::{AudioLevels, Speaker};

#[derive(Debug, Clone, PartialEq)]
pub struct AudioFrame {
    pub speaker: Speaker,
    pub sample_rate_hz: u32,
    pub start_ms: i64,
    pub samples: Vec<f32>,
}

pub trait AudioCapturePort: Send {
    fn next_frame(&mut self) -> Result<Option<AudioFrame>, AudioError>;
    fn levels(&self) -> AudioLevels;
}
