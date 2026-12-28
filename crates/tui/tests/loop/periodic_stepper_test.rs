//! Upstream: symfony/tui Tests/Loop/PeriodicStepperTest.php

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::r#loop::PeriodicStepper;

#[test]
fn testConstructorRejectsInvalidInterval() {
    assert!(matches!(
        PeriodicStepper::new(0.0),
        Err(Exception::InvalidArgument(_))
    ));
}

#[test]
fn testEveryMsRejectsInvalidInterval() {
    assert!(matches!(
        PeriodicStepper::every_ms(0, 8),
        Err(Exception::InvalidArgument(_))
    ));
}

#[test]
fn testAdvanceAccumulatesElapsedDelta() {
    let mut stepper = PeriodicStepper::with_max_steps_per_update(0.1, 5).unwrap();

    assert_eq!(stepper.advance(Some(0.05)), 0);
    assert_eq!(stepper.advance(Some(0.05)), 1);
}

#[test]
fn testAdvanceCapsLargeDelta() {
    let mut stepper = PeriodicStepper::with_max_steps_per_update(0.1, 3).unwrap();

    assert_eq!(stepper.advance(Some(1.0)), 3);
}

#[test]
fn testSetIntervalResetsAccumulatedState() {
    let mut stepper = PeriodicStepper::with_max_steps_per_update(0.1, 5).unwrap();
    stepper.advance(Some(0.05));

    stepper.set_interval_seconds(0.2).unwrap();

    assert_eq!(stepper.advance(Some(0.1)), 0);
    assert_eq!(stepper.advance(Some(0.1)), 1);
}

#[test]
fn testTheRejectedIntervalIsReported() {
    assert_eq!(
        PeriodicStepper::new(-0.25).unwrap_err().message(),
        "Interval must be greater than 0, got \"-0.25\"."
    );
}
