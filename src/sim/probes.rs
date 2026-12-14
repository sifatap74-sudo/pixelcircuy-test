use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub struct OscilloscopeBuffer {
    pub samples: VecDeque<(f64, f64)>,
    pub capacity: usize,
    pub time_per_div_ms: f64,
    pub volts_per_div: f64,
}

impl Default for OscilloscopeBuffer {
    fn default() -> Self {
        Self::new(400)
    }
}

impl OscilloscopeBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples: VecDeque::with_capacity(capacity),
            capacity,
            time_per_div_ms: 5.0,
            volts_per_div: 2.0,
        }
    }

    pub fn push(&mut self, t_sec: f64, voltage: f64) {
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back((t_sec, voltage));
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn rms_voltage(&self) -> Option<f64> {
        if self.samples.is_empty() {
            return None;
        }
        let sum_sq: f64 = self.samples.iter().map(|(_, v)| v * v).sum();
        Some((sum_sq / self.samples.len() as f64).sqrt())
    }
}
