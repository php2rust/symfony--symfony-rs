//! `Symfony\Component\Tui\Loop\FixedStepAccumulator`: converts elapsed time
//! into bounded fixed-step counts.
//!
//! Upstream: symfony/tui Loop/FixedStepAccumulator.php

use php2rs_compatibility_tools::value::numeric::float_to_string;

use crate::exception::{Exception, Result};
use crate::php;

/// `FixedStepAccumulator`.
#[derive(Debug, Clone, PartialEq)]
pub struct FixedStepAccumulator {
    accumulator: f64,
    steps_per_second: f64,
    max_steps_per_update: i64,
}

fn check_steps_per_second(steps_per_second: f64) -> Result<()> {
    if steps_per_second <= 0.0 {
        return Err(Exception::InvalidArgument(format!(
            "Steps per second must be greater than 0, got \"{}\".",
            float_to_string(steps_per_second)
        )));
    }
    Ok(())
}

impl FixedStepAccumulator {
    /// `new FixedStepAccumulator($stepsPerSecond)`: at most 5 steps per
    /// update.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the rate is not greater than 0.
    pub fn new(steps_per_second: f64) -> Result<Self> {
        Self::with_max_steps_per_update(steps_per_second, 5)
    }

    /// `new FixedStepAccumulator($stepsPerSecond, $maxStepsPerUpdate)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the rate or the cap is not greater
    /// than 0.
    pub fn with_max_steps_per_update(
        steps_per_second: f64,
        max_steps_per_update: i64,
    ) -> Result<Self> {
        check_steps_per_second(steps_per_second)?;

        if max_steps_per_update < 1 {
            return Err(Exception::InvalidArgument(format!(
                "Max steps per update must be greater than 0, got {max_steps_per_update}."
            )));
        }

        Ok(Self {
            accumulator: 0.0,
            steps_per_second,
            max_steps_per_update,
        })
    }

    /// The number of fixed logic steps to execute for this update.
    pub fn compute_steps(&mut self, delta_time: f64) -> i64 {
        self.accumulator += php::max(0.0, delta_time) * self.steps_per_second;

        let mut steps = php::int_floor(self.accumulator);
        if steps > 0 {
            // Take every whole step out of the accumulator, keeping only the
            // fraction. Capping the count without clearing the rest turns a
            // stall into a backlog that is paid back at cap speed over the
            // following updates -- ten idle seconds run the animation at
            // full tilt for the next two -- when the point of the cap is to
            // drop the time that was missed.
            #[expect(
                clippy::cast_precision_loss,
                reason = "PHP subtracts the int from the float"
            )]
            {
                self.accumulator -= steps as f64;
            }
            steps = self.max_steps_per_update.min(steps);
        }

        steps
    }

    /// `setStepsPerSecond()`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the rate is not greater than 0.
    pub fn set_steps_per_second(&mut self, steps_per_second: f64) -> Result<()> {
        check_steps_per_second(steps_per_second)?;
        self.steps_per_second = steps_per_second;
        Ok(())
    }

    /// `reset()`.
    pub fn reset(&mut self) {
        self.accumulator = 0.0;
    }
}
