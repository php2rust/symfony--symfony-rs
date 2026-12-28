//! `Symfony\Component\Tui\Loop\PeriodicStepper`: converts elapsed time into
//! periodic fixed-step counts.
//!
//! Upstream: symfony/tui Loop/PeriodicStepper.php

use php2rs_compatibility_tools::value::numeric::float_to_string;

use super::{FixedStepAccumulator, LoopClock};
use crate::exception::{Exception, Result};

/// `PeriodicStepper`.
#[derive(Debug, Clone, PartialEq)]
pub struct PeriodicStepper {
    interval_seconds: f64,
    accumulator: FixedStepAccumulator,
    clock: LoopClock,
}

fn check_interval_seconds(interval_seconds: f64) -> Result<()> {
    if interval_seconds <= 0.0 {
        return Err(Exception::InvalidArgument(format!(
            "Interval must be greater than 0, got \"{}\".",
            float_to_string(interval_seconds)
        )));
    }
    Ok(())
}

fn check_interval_ms(interval_ms: i64) -> Result<()> {
    if interval_ms <= 0 {
        return Err(Exception::InvalidArgument(format!(
            "Interval must be greater than 0, got {interval_ms}."
        )));
    }
    Ok(())
}

/// `$intervalMs / 1000`.
#[expect(clippy::cast_precision_loss, reason = "PHP divides the int as a float")]
fn ms_to_seconds(interval_ms: i64) -> f64 {
    interval_ms as f64 / 1000.0
}

impl PeriodicStepper {
    /// `new PeriodicStepper($intervalSeconds)`: at most 8 steps per update.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the interval is not greater than 0.
    pub fn new(interval_seconds: f64) -> Result<Self> {
        Self::with_max_steps_per_update(interval_seconds, 8)
    }

    /// `new PeriodicStepper($intervalSeconds, $maxStepsPerUpdate)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the interval or the cap is not
    /// greater than 0.
    pub fn with_max_steps_per_update(
        interval_seconds: f64,
        max_steps_per_update: i64,
    ) -> Result<Self> {
        check_interval_seconds(interval_seconds)?;

        Ok(Self {
            interval_seconds,
            accumulator: FixedStepAccumulator::with_max_steps_per_update(
                1.0 / interval_seconds,
                max_steps_per_update,
            )?,
            clock: LoopClock::default(),
        })
    }

    /// `PeriodicStepper::everyMs($intervalMs, $maxStepsPerUpdate)`; upstream
    /// defaults the cap to 8.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the interval or the cap is not
    /// greater than 0.
    pub fn every_ms(interval_ms: i64, max_steps_per_update: i64) -> Result<Self> {
        check_interval_ms(interval_ms)?;

        Self::with_max_steps_per_update(ms_to_seconds(interval_ms), max_steps_per_update)
    }

    /// The number of steps for the time elapsed since the last call, or for
    /// `delta_time`.
    pub fn advance(&mut self, delta_time: Option<f64>) -> i64 {
        self.accumulator
            .compute_steps(self.clock.advance(delta_time))
    }

    /// `reset()`.
    pub fn reset(&mut self) {
        self.accumulator.reset();
        self.clock.reset(None);
    }

    /// `setIntervalSeconds()`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the interval is not greater than 0.
    pub fn set_interval_seconds(&mut self, interval_seconds: f64) -> Result<()> {
        check_interval_seconds(interval_seconds)?;

        self.interval_seconds = interval_seconds;
        self.accumulator
            .set_steps_per_second(1.0 / interval_seconds)?;
        self.reset();
        Ok(())
    }

    /// `setIntervalMs()`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the interval is not greater than 0.
    pub fn set_interval_ms(&mut self, interval_ms: i64) -> Result<()> {
        check_interval_ms(interval_ms)?;

        self.set_interval_seconds(ms_to_seconds(interval_ms))
    }

    /// `getIntervalSeconds()`.
    #[must_use]
    pub fn get_interval_seconds(&self) -> f64 {
        self.interval_seconds
    }
}
