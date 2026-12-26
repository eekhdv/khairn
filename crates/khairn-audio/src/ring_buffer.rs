/// Fixed-capacity ring buffer for PCM samples (`f32`).
///
/// Pre-allocates once at construction so push operations never allocate on the heap
/// inside real-time audio callbacks (ADR-0002).
#[derive(Debug)]
pub struct PcmRingBuffer {
    buf: Vec<f32>,
    write_pos: usize,
    read_pos: usize,
    len: usize,
}

impl PcmRingBuffer {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            buf: vec![0.0; cap],
            write_pos: 0,
            read_pos: 0,
            len: 0,
        }
    }

    /// Pushes one sample without allocating. Drops the oldest sample if full.
    pub fn push(&mut self, sample: f32) {
        let cap = self.buf.len();
        self.buf[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) % cap;
        if self.len == cap {
            self.read_pos = (self.read_pos + 1) % cap;
        } else {
            self.len += 1;
        }
    }

    pub fn pop_batch(&mut self, max_items: usize, out: &mut Vec<f32>) {
        out.clear();
        let count = self.len.min(max_items);
        let cap = self.buf.len();
        for _ in 0..count {
            out.push(self.buf[self.read_pos]);
            self.read_pos = (self.read_pos + 1) % cap;
            self.len -= 1;
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Computes root-mean-square energy of a PCM frame.
pub fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f32 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f32).sqrt()
}

/// Lightweight heuristic flagging potential acoustic bleed when both mic and system
/// output are simultaneously energetic (surfaces calm "Headphones recommended" hint).
pub fn detect_echo_risk(mic_rms: f32, system_rms: f32) -> bool {
    mic_rms > 0.08 && system_rms > 0.08
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_full_ring_buffer_when_pushed_then_overwrites_oldest_without_growing() {
        let mut rb = PcmRingBuffer::new(3);
        rb.push(1.0);
        rb.push(2.0);
        rb.push(3.0);
        rb.push(4.0);
        assert_eq!(rb.len(), 3);
        let mut out = Vec::new();
        rb.pop_batch(10, &mut out);
        assert_eq!(out, vec![2.0, 3.0, 4.0]);
    }

    #[test]
    fn given_simultaneous_loud_channels_when_checked_then_flags_echo_risk() {
        assert!(detect_echo_risk(0.15, 0.22));
        assert!(!detect_echo_risk(0.15, 0.01));
    }
}
