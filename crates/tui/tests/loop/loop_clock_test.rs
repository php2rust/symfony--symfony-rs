//! Upstream: symfony/tui Tests/Loop/LoopClockTest.php

use std::thread;
use std::time::Duration;

use php2rs_rustfony_tui::r#loop::LoopClock;

#[test]
fn testAdvanceWithExplicitDeltaAdvancesInternalTime() {
    let mut clock = LoopClock::new(Some(100.0));

    let elapsed = clock.advance(Some(0.25));

    assert_eq!(elapsed, 0.25);
    assert_eq!(clock.now(), 100.25);
}

#[test]
fn testAdvanceWithoutDeltaUsesWallClockElapsedTime() {
    let mut clock = LoopClock::default();
    thread::sleep(Duration::from_micros(1000));

    let elapsed = clock.advance(None);

    assert!(elapsed > 0.0);
}

#[test]
fn testResetSetsCurrentTime() {
    let mut clock = LoopClock::new(Some(100.0));
    clock.reset(Some(42.0));

    assert_eq!(clock.now(), 42.0);
}
