//! Upstream: symfony/tui Tests/Loop/FixedStepAccumulatorTest.php

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::r#loop::FixedStepAccumulator;

#[test]
fn testConstructorRejectsInvalidArguments() {
    assert!(matches!(
        FixedStepAccumulator::new(0.0),
        Err(Exception::InvalidArgument(_))
    ));
}

#[test]
fn testComputeStepsAccumulatesFractionalDelta() {
    let mut accumulator = FixedStepAccumulator::with_max_steps_per_update(60.0, 5).unwrap();

    assert_eq!(accumulator.compute_steps(1.0 / 120.0), 0);
    assert_eq!(accumulator.compute_steps(1.0 / 120.0), 1);
}

#[test]
fn testComputeStepsCapsLargeDelta() {
    let mut accumulator = FixedStepAccumulator::with_max_steps_per_update(60.0, 5).unwrap();

    assert_eq!(accumulator.compute_steps(1.0), 5);
}

#[test]
fn testSetStepsPerSecondAffectsStepCount() {
    let mut accumulator = FixedStepAccumulator::with_max_steps_per_update(60.0, 5).unwrap();
    accumulator.set_steps_per_second(30.0).unwrap();

    assert_eq!(accumulator.compute_steps(1.0 / 60.0), 0);
    assert_eq!(accumulator.compute_steps(1.0 / 60.0), 1);
}

#[test]
fn testResetClearsResidualAccumulation() {
    let mut accumulator = FixedStepAccumulator::with_max_steps_per_update(60.0, 5).unwrap();
    assert_eq!(accumulator.compute_steps(1.0 / 120.0), 0);

    accumulator.reset();

    assert_eq!(accumulator.compute_steps(1.0 / 120.0), 0);
}

/// The cap bounds the work one update may do; the time above it is time
/// that was missed, not work owed.
#[test]
fn testTimeAboveTheCapIsDroppedRatherThanQueued() {
    let mut accumulator = FixedStepAccumulator::with_max_steps_per_update(10.0, 5).unwrap();

    // Ten seconds went by in one update: a hundred steps' worth.
    assert_eq!(accumulator.compute_steps(10.0), 5);

    // The updates that follow run at their own rate again.
    for i in 0..20 {
        assert_eq!(
            accumulator.compute_steps(0.1),
            1,
            "Update {i} is not paying back the stall."
        );
    }
}

#[test]
fn testTheFractionSurvivesADroppedBacklog() {
    let mut accumulator = FixedStepAccumulator::with_max_steps_per_update(10.0, 5).unwrap();

    accumulator.compute_steps(10.05);

    // 0.5 of a step was left over, so the next half step completes it.
    assert_eq!(accumulator.compute_steps(0.05), 1);
}

#[test]
fn testTheRejectedStepRateIsReported() {
    assert_eq!(
        FixedStepAccumulator::new(-0.5).unwrap_err().message(),
        "Steps per second must be greater than 0, got \"-0.5\"."
    );
}
