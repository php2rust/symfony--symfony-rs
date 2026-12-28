//! Upstream: symfony/phpunit-bridge Tests/ClockMockTest.php
//!
//! `ClockMock::register(__CLASS__)` has no Rust counterpart: the tests
//! call the module's functions. The mocked clock is thread-local and each
//! test runs on its own thread, so no lock is needed.

use php2rs_rustfony_phpunit_bridge::clock_mock::{
    date, gmdate, hrtime, microtime, sleep, strtotime, time, usleep, with_clock_mock,
};

/// Holds the global clock, which every thread shares: the mock follows a
/// `MockClock` that another test sets.
struct SetUp {
    #[cfg(feature = "clock")]
    _clock: symfony_clock::test::ClockSensitiveGuard,
}

fn set_up() -> SetUp {
    let set_up = SetUp {
        #[cfg(feature = "clock")]
        _clock: symfony_clock::test::ClockSensitiveTrait::before_test(),
    };
    with_clock_mock(Some(1_234_567_890.125));
    set_up
}

#[test]
fn testTime() {
    let _set_up = set_up();
    assert_eq!(1_234_567_890, time());
}

#[test]
fn testSleep() {
    let _set_up = set_up();
    sleep(2).unwrap();
    assert_eq!(1_234_567_892, time());
}

#[test]
fn testMicrotime() {
    let _set_up = set_up();
    assert_eq!(microtime(false), "0.12500000 1234567890");
}

#[test]
fn testMicrotimeAsFloat() {
    let _set_up = set_up();
    assert_eq!(microtime(true), 1_234_567_890.125);
}

#[test]
fn testUsleep() {
    let _set_up = set_up();
    usleep(2).unwrap();
    assert_eq!(microtime(true), 1_234_567_890.125_002);
}

#[test]
fn testDate() {
    let _set_up = set_up();
    assert_eq!("1234567890", date("U", None));
}

#[test]
fn testGmDate() {
    let _set_up = set_up();
    with_clock_mock(Some(1_555_075_769.0));

    assert_eq!("1555075769", gmdate("U", None));
}

#[test]
fn testHrTime() {
    let _set_up = set_up();
    assert_eq!(hrtime(false), [1_234_567_890, 125_000_000]);
}

#[test]
fn testHrTimeAsNumber() {
    let _set_up = set_up();
    assert_eq!(hrtime(true), 1_234_567_890_125_000_000);
}

#[test]
fn testHrTimeAsNumberWithLeadingZerosInTheNanoseconds() {
    let _set_up = set_up();
    with_clock_mock(Some(1_234_567_890.062_5));

    assert_eq!(hrtime(false), [1_234_567_890, 62_500_000]);
    assert_eq!(hrtime(true), 1_234_567_890_062_500_000);
}

#[test]
fn testHrTimeWithoutClockMock() {
    let _set_up = set_up();
    with_clock_mock(None);

    assert!(hrtime(false).as_array().unwrap()[0] > 0);
    assert!(hrtime(true).as_number().unwrap() > 0);
}

#[test]
fn testStrToTime() {
    let _set_up = set_up();
    assert_eq!(Some(1_234_567_890), strtotime("now", None).unwrap());
}

/// The tests that change the global clock, which every thread shares.
#[cfg(feature = "clock")]
mod global_clock {
    use std::sync::Arc;

    use symfony_clock::{Clock, MockClock, NativeClock};

    use super::*;

    /// `Clock::set($clock = new MockClock($now))`.
    fn set_mock_clock(now: &str) -> Arc<MockClock> {
        let clock = Arc::new(MockClock::new(now, None).unwrap());
        Clock::set(clock.clone());
        clock
    }

    #[test]
    fn testFollowsTheGlobalMockClock() {
        let _set_up = set_up();
        let clock = set_mock_clock("2020-01-01 00:00:00.5 UTC");

        assert_eq!(1_577_836_800, time());
        assert_eq!(microtime(true), 1_577_836_800.5);
        assert_eq!(microtime(false), "0.50000000 1577836800");
        assert_eq!(hrtime(false), [1_577_836_800, 500_000_000]);
        assert_eq!(hrtime(true), 1_577_836_800_500_000_000);
        assert_eq!("2020-01-01 00:00:00", gmdate("Y-m-d H:i:s", None));

        sleep(2).unwrap();
        usleep(250_000).unwrap();
        assert_eq!(
            "2020-01-01 00:00:02.750000",
            clock.now().format("Y-m-d H:i:s.u")
        );

        clock.modify("+1 hour").unwrap();
        assert_eq!(microtime(true), 1_577_840_402.75);

        Clock::set(Arc::new(NativeClock::new(None).unwrap()));
        assert_eq!(microtime(true), 1_234_567_890.125);
    }

    #[test]
    fn testIgnoresAGlobalMockClockSetBeforeEnablingTheMock() {
        let _set_up = set_up();
        let clock = set_mock_clock("2020-01-01 00:00:00 UTC");
        with_clock_mock(Some(1_234_567_890.125));

        sleep(2).unwrap();

        assert_eq!(1_234_567_892, time());
        assert_eq!("2020-01-01 00:00:00", clock.now().format("Y-m-d H:i:s"));
    }

    #[test]
    fn testIgnoresTheGlobalMockClockWhenDisabled() {
        let _set_up = set_up();
        with_clock_mock(None);
        set_mock_clock("2020-01-01 00:00:00 UTC");

        assert!(time() > 1_577_836_800);
    }
}
