//! Zero-allocation rolling frame-budget telemetry ring buffer for diagnostics HUDs & profiling.

const RING_LEN: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameSample {
    pub step_us: u32,
    pub prim_count: u16,
    pub spark_count: u16,
    pub want_fps: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MetricsSummary {
    pub samples: u32,
    pub avg_us: f32,
    pub p95_us: u32,
    pub max_us: u32,
    pub last_prims: u16,
    pub last_sparks: u16,
    pub last_fps: u16,
}

#[derive(Clone, Debug)]
pub struct FrameMetrics {
    ring: [FrameSample; RING_LEN],
    head: usize,
    count: usize,
}

impl Default for FrameMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameMetrics {
    pub const fn new() -> Self {
        Self {
            ring: [FrameSample {
                step_us: 0,
                prim_count: 0,
                spark_count: 0,
                want_fps: 60,
            }; RING_LEN],
            head: 0,
            count: 0,
        }
    }

    #[inline]
    pub fn push(&mut self, sample: FrameSample) {
        self.ring[self.head] = sample;
        self.head = (self.head + 1) % RING_LEN;
        if self.count < RING_LEN {
            self.count += 1;
        }
    }

    pub fn clear(&mut self) {
        self.head = 0;
        self.count = 0;
    }

    pub fn summary(&self) -> MetricsSummary {
        if self.count == 0 {
            return MetricsSummary::default();
        }
        let mut times = [0u32; RING_LEN];
        let mut sum: u64 = 0;
        let mut max_us = 0u32;
        for (i, slot) in times.iter_mut().take(self.count).enumerate() {
            let s = self.ring[i];
            *slot = s.step_us;
            sum += s.step_us as u64;
            max_us = max_us.max(s.step_us);
        }
        let slice = &mut times[..self.count];
        slice.sort_unstable();
        let p95_idx = ((self.count * 95) / 100).min(self.count - 1);
        let last_idx = (self.head + RING_LEN - 1) % RING_LEN;
        let last = self.ring[last_idx];
        MetricsSummary {
            samples: self.count as u32,
            avg_us: (sum as f32) / (self.count as f32),
            p95_us: slice[p95_idx],
            max_us,
            last_prims: last.prim_count,
            last_sparks: last.spark_count,
            last_fps: last.want_fps,
        }
    }
}
