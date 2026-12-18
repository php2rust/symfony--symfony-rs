//! Upstream: symfony/phpunit-bridge Tests/ClockMockTest.php
//!
//! `ClockMock::register(__CLASS__)` has no Rust counterpart: the tests
//! call the module's functions. The mocked clock is thread-local and each
//! test runs on its own thread, so no lock is needed.

use symfony_phpunit_bridge::clock_mock::{
    date, gmdate, hrtime, microtime, sleep, strtotime, time, usleep, with_clock_mock,
};

fn set_up() {
    with_clock_mock(Some(1_234_567_890.125));
}

#[test]
fn testTime() {
    set_up();
    assert_eq!(1_234_567_890, time());
}

#[test]
fn testSleep() {
    set_up();
    sleep(2).unwrap();
    assert_eq!(1_234_567_892, time());
}

#[test]
fn testMicrotime() {
    set_up();
    assert_eq!(microtime(false), "0.12500000 1234567890");
}

#[test]
fn testMicrotimeAsFloat() {
    set_up();
    assert_eq!(microtime(true), 1_234_567_890.125);
}

#[test]
fn testUsleep() {
    set_up();
    usleep(2).unwrap();
    assert_eq!(microtime(true), 1_234_567_890.125_002);
}

#[test]
fn testDate() {
    set_up();
    assert_eq!("1234567890", date("U", None));
}

#[test]
fn testGmDate() {
    set_up();
    with_clock_mock(Some(1_555_075_769.0));

    assert_eq!("1555075769", gmdate("U", None));
}

#[test]
fn testHrTime() {
    set_up();
    assert_eq!(hrtime(false), [1_234_567_890, 125_000_000]);
}

#[test]
fn testHrTimeAsNumber() {
    set_up();
    assert_eq!(hrtime(true), 1_234_567_890_125_000_000);
}

#[test]
fn testHrTimeAsNumberWithLeadingZerosInTheNanoseconds() {
    set_up();
    with_clock_mock(Some(1_234_567_890.062_5));

    assert_eq!(hrtime(false), [1_234_567_890, 62_500_000]);
    assert_eq!(hrtime(true), 1_234_567_890_062_500_000);
}

#[test]
fn testHrTimeWithoutClockMock() {
    set_up();
    with_clock_mock(None);

    assert!(hrtime(false).as_array().unwrap()[0] > 0);
    assert!(hrtime(true).as_number().unwrap() > 0);
}

#[test]
fn testStrToTime() {
    set_up();
    assert_eq!(Some(1_234_567_890), strtotime("now", None).unwrap());
}
