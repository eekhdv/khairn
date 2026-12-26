/// Simple RMS energy-threshold Voice Activity Detection (VAD) gate.
#[derive(Debug, Clone, Copy)]
pub struct VadGate {
    energy_threshold: f32,
}

impl VadGate {
    pub fn new(energy_threshold: f32) -> Self {
        Self { energy_threshold }
    }

    pub fn is_speech(&self, samples: &[f32]) -> bool {
        if samples.is_empty() {
            return false;
        }
        let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
        let rms = (sum_sq / samples.len() as f32).sqrt();
        rms >= self.energy_threshold
    }
}

impl Default for VadGate {
    fn default() -> Self {
        Self::new(0.02)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_silence_and_speech_when_gated_then_classifies_accurately() {
        let gate = VadGate::default();
        assert!(!gate.is_speech(&[0.001, -0.002, 0.0]));
        assert!(gate.is_speech(&[0.1, -0.1, 0.12]));
    }
}
