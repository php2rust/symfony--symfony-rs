//! Upstream: symfony/messenger Tests/Cooldown/CooldownStatusTest.php

use php2rs_rustfony_messenger::cooldown::CooldownStatus;
use symfony_clock::php::DateTimeImmutable;

#[test]
fn testInactiveStatusIsNotCoolingDown() {
    let status = CooldownStatus::inactive();

    assert!(!status.is_cooling_down());
    assert!(status.get_end().is_none());
}

#[test]
fn testUntilStatusIsCoolingDownUntilTheGivenEnd() {
    let end = DateTimeImmutable::new("2026-10-15 10:00:00+00:00", None).unwrap();

    let status = CooldownStatus::until(end.clone());

    assert!(status.is_cooling_down());
    assert_eq!(Some(&end), status.get_end());
}

#[test]
fn testIndefiniteStatusIsCoolingDownWithoutAKnownEnd() {
    let status = CooldownStatus::indefinite();

    assert!(status.is_cooling_down());
    assert!(status.get_end().is_none());
}
