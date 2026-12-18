//! `Symfony\Component\Tui\Loop\LoopClock`: a small monotonic-ish clock
//! abstraction for game and animation loops.
//!
//! Upstream: symfony/tui Loop/LoopClock.php

use crate::php;

/// `LoopClock`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopClock {
    time: f64,
}

impl Default for LoopClock {
    /// `new LoopClock()`: the current time.
    fn default() -> Self {
        Self::new(None)
    }
}

impl LoopClock {
    /// `new LoopClock($time)`: without a time, `hrtime(true) / 1e9`.
    #[must_use]
    pub fn new(time: Option<f64>) -> Self {
        Self {
            time: time.unwrap_or_else(php::hrtime),
        }
    }

    /// Advance clock state and return elapsed seconds since previous
    /// advance.
    pub fn advance(&mut self, delta_time: Option<f64>) -> f64 {
        let Some(delta_time) = delta_time else {
            let now = php::hrtime();
            let elapsed = php::max(0.0, now - self.time);
            self.time = now;

            return elapsed;
        };

        let elapsed = php::max(0.0, delta_time);
        self.time += elapsed;

        elapsed
    }

    /// `now()`.
    #[must_use]
    pub fn now(self) -> f64 {
        self.time
    }

    /// `reset($time)`: without a time, `hrtime(true) / 1e9`.
    pub fn reset(&mut self, time: Option<f64>) {
        self.time = time.unwrap_or_else(php::hrtime);
    }
}
