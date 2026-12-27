/// Simple RMS energy-threshold Voice Activity Detection (VAD) gate.
#[derive(Debug, Clone, Copy)]
pub struct VadGate {
    energy_threshold: f32,
}

impl VadGate {
    pub fn new(energy_threshold: f32) -> Self {
        Self { energy_threshold }
    }

    pub fn threshold(&self) -> f32 {
        self.energy_threshold
    }

    pub fn rms(samples: &[f32]) -> f32 {
        if samples.is_empty() {
            return 0.0;
        }
        let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
        (sum_sq / samples.len() as f32).sqrt()
    }

    pub fn is_speech(&self, samples: &[f32]) -> bool {
        Self::rms(samples) >= self.energy_threshold
    }
}

impl Default for VadGate {
    fn default() -> Self {
        // Conversational laptop mic speech typically lands around RMS 0.006 - 0.02.
        Self::new(0.0055)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_silence_and_speech_when_gated_then_classifies_accurately() {
        let gate = VadGate::default();
        assert!(!gate.is_speech(&[0.001, -0.001, 0.0]));
        assert!(gate.is_speech(&[0.012, -0.012, 0.014]));
        assert!(gate.is_speech(&[0.1, -0.1, 0.12]));
    }
}
