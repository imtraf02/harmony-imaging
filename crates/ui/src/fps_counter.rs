//! Rolling-average FPS counter.
//!
//! Samples the last N frame durations for a stable display value.

use std::collections::VecDeque;
use std::time::Instant;

const WINDOW: usize = 60;

pub struct FpsCounter {
    last: Instant,
    samples: VecDeque<f32>,
}

impl Default for FpsCounter {
    fn default() -> Self {
        Self {
            last: Instant::now(),
            samples: VecDeque::with_capacity(WINDOW),
        }
    }
}

impl FpsCounter {
    pub fn tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        if self.samples.len() == WINDOW {
            self.samples.pop_front();
        }
        self.samples.push_back(dt);
    }

    pub fn fps(&self) -> f32 {
        if self.samples.is_empty() {
            return 0.0;
        }
        let avg_dt: f32 = self.samples.iter().sum::<f32>() / self.samples.len() as f32;
        if avg_dt == 0.0 {
            0.0
        } else {
            1.0 / avg_dt
        }
    }
}
