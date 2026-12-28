//! Upstream: symfony/tui Tests/Event/TickEventTest.php

use php2rs_rustfony_tui::event::TickEvent;

#[test]
fn testDeltaTimeDefaultsToZero() {
    let event = TickEvent::default();

    assert_eq!(event.get_delta_time(), 0.0);
}

#[test]
fn testDeltaTimeCanBeProvided() {
    let event = TickEvent::new(0.125);

    assert_eq!(event.get_delta_time(), 0.125);
}

#[test]
fn testHasNoBusyHintByDefault() {
    let event = TickEvent::default();

    assert!(!event.has_busy_hint());
    assert!(!event.is_busy());
}

#[test]
fn testSetBusyTrueMarksBusy() {
    let mut event = TickEvent::default();
    event.set_busy(true);

    assert!(event.has_busy_hint());
    assert!(event.is_busy());
}

#[test]
fn testSetBusyFalseMarksIdle() {
    let mut event = TickEvent::default();
    event.set_busy(false);

    assert!(event.has_busy_hint());
    assert!(!event.is_busy());
}
