//! ClockBeforeClassTest.php at symfony/clock
//! 945ea3b64d6da9c1c2c354fe5c07b27455df6442. Names and assertions are
//! PHPUnit's.
//!
//! PHPUnit runs, in order: the trait's `#[BeforeClass]`
//! `saveClockBeforeTest()`, the class's `setUpBeforeClass()`, the
//! `#[Before]` hook, the test, the `#[After]` hook and
//! `tearDownAfterClass()`. The test calls them in that order, after
//! taking `ClockSensitiveTrait::before_test()` (which only saves the
//! current clock) so that the class hooks too change the global clock
//! while no other test of the process uses it.
//!
//! Upstream: symfony/clock Tests/ClockBeforeClassTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_rustfony_clock::test::ClockSensitiveTrait;
use php2rs_rustfony_clock::{Clock, MockClock, NativeClock, SharedClock};

type TestResult = Result<(), Box<dyn std::error::Error>>;

static CLOCK: Mutex<Option<SharedClock>> = Mutex::new(None);

fn class_clock() -> Option<SharedClock> {
    CLOCK.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn setUpBeforeClass() -> TestResult {
    *CLOCK.lock().unwrap_or_else(PoisonError::into_inner) =
        Some(ClockSensitiveTrait::mock_time(true)?);
    Ok(())
}

fn tearDownAfterClass() {
    *CLOCK.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

#[test]
fn testMockClock() -> TestResult {
    let guard = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::save_clock_before_test(true);
    setUpBeforeClass()?;
    ClockSensitiveTrait::save_clock_before_test(true);

    let saved = class_clock().ok_or("no class clock")?;
    assert!(saved.is::<MockClock>());
    assert!(Clock::get().is::<NativeClock>());

    let clock = ClockSensitiveTrait::mock_time(true)?;
    assert!(Clock::get().is::<MockClock>());
    assert!(Arc::ptr_eq(&Clock::get(), &clock));

    assert!(!Arc::ptr_eq(&clock, &saved));

    ClockSensitiveTrait::restore_clock_after_test();
    ClockSensitiveTrait::save_clock_before_test(true);

    assert!(saved.is::<MockClock>());
    assert!(Clock::get().is::<NativeClock>());

    let clock = ClockSensitiveTrait::mock_time(true)?;
    assert!(Clock::get().is::<MockClock>());
    assert!(Arc::ptr_eq(&Clock::get(), &clock));

    assert!(!Arc::ptr_eq(&clock, &saved));

    drop(guard);
    tearDownAfterClass();
    Ok(())
}
