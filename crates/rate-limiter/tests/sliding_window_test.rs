//! Upstream: symfony/rate-limiter Tests/Policy/SlidingWindowTest.php
//!
//! PHPUnit group `time-sensitive`: each test mocks the clock.

use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::{sleep, usleep};
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpObject, Value};
use php2rs_rustfony_rate_limiter::policy::sliding_window::SlidingWindow;
use php2rs_rustfony_rate_limiter::state_classes::StateClasses;
use php2rs_rustfony_rate_limiter::{LimiterStateInterface, State};

use crate::support::{assert_delta, assert_error, assert_rejected, gadget_payload, time_sensitive};

#[test]
fn testGetExpirationTime() {
    let _clock = time_sensitive();
    let window = SlidingWindow::new("foo", 10).unwrap();
    assert_eq!(Some(2 * 10), window.get_expiration_time());
    assert_eq!(Some(2 * 10), window.get_expiration_time());

    let data = serialize(&Value::Object(Arc::new(window) as State as _));
    sleep(10);
    let cached = StateClasses::new().unserialize(data.as_bytes()).unwrap();
    assert_eq!(Some(10), cached.get_expiration_time());
    let object: &dyn PhpObject = &*cached;
    let cached_window = object.downcast_ref::<SlidingWindow>().unwrap();

    let new = SlidingWindow::create_from_previous_window(cached_window, 15).unwrap();
    assert_eq!(Some(2 * 15), new.get_expiration_time());

    usleep(10);
    assert!(new.get_expiration_time().is_some());
}

#[test]
fn testInvalidInterval() {
    let _clock = time_sensitive();
    assert_error(
        SlidingWindow::new("foo", 0),
        "Symfony\\Component\\RateLimiter\\Exception\\InvalidIntervalException",
        "",
    );
}

#[test]
fn testLongInterval() {
    let _clock = time_sensitive();
    let mut window = SlidingWindow::new("foo", 60).unwrap();
    assert_eq!(0, window.get_hit_count());
    window.add(20);
    assert_eq!(20, window.get_hit_count());

    sleep(60);
    let new = SlidingWindow::create_from_previous_window(&window, 60).unwrap();
    assert_eq!(20, new.get_hit_count());

    sleep(30);
    assert_eq!(10, new.get_hit_count());

    sleep(30);
    assert_eq!(0, new.get_hit_count());

    sleep(30);
    assert_eq!(0, new.get_hit_count());
}

#[test]
fn testLongIntervalCreate() {
    let _clock = time_sensitive();
    let window = SlidingWindow::new("foo", 60).unwrap();

    sleep(300);
    let new = SlidingWindow::create_from_previous_window(&window, 60).unwrap();
    assert!(!new.is_expired());
}

#[test]
fn testCreateFromPreviousWindowUsesMicrotime() {
    let _clock = time_sensitive();
    let mut window = SlidingWindow::new("foo", 8).unwrap();
    window.add(1);

    usleep(11_600_000); // wait just under 12s (8+4)
    let mut new = SlidingWindow::create_from_previous_window(&window, 4).unwrap();
    new.add(1);

    // should be 400ms left (12 - 11.6)
    assert_delta(0.4, new.calculate_time_for_tokens(1, 1), 0.1);
}

#[test]
fn testIsExpiredUsesMicrotime() {
    let _clock = time_sensitive();
    let window = SlidingWindow::new("foo", 10).unwrap();

    usleep(10_100_000);
    assert!(window.is_expired());
}

#[test]
fn testGetRetryAfterUsesMicrotime() {
    let _clock = time_sensitive();
    let mut window = SlidingWindow::new("foo", 10).unwrap();
    window.add(1);

    usleep(9_500_000);
    // should be 500ms left (10 - 9.5)
    assert_delta(0.5, window.calculate_time_for_tokens(1, 1), 0.1);
}

#[test]
fn testCreateAtExactTime() {
    let _clock = time_sensitive();
    let window = SlidingWindow::new("foo", 10).unwrap();
    assert_delta(30.0, window.calculate_time_for_tokens(1, 4), 1e-9);

    let mut window = SlidingWindow::new("foo", 10).unwrap();
    window.add(1);
    let window = SlidingWindow::create_from_previous_window(&window, 10).unwrap();
    sleep(10);
    assert_delta(30.0, window.calculate_time_for_tokens(1, 4), 1e-9);
}

#[test]
fn testCalculateTimeForTokensWaitsForTheEndOfTheWindowToReleaseItsHits() {
    let _clock = time_sensitive();
    let mut window = SlidingWindow::new("foo", 20).unwrap();
    window.add(10);

    // the hits of the current window count in full until it ends, the first one fades out right after
    assert_delta(20.0, window.calculate_time_for_tokens(10, 1), 0.01);
}

#[test]
fn testCalculateTimeForTokensWhenThePreviousWindowReleasesEnoughHits() {
    let _clock = time_sensitive();
    let mut window = SlidingWindow::new("foo", 20).unwrap();
    window.add(10);
    sleep(20);
    let mut window = SlidingWindow::create_from_previous_window(&window, 20).unwrap();
    sleep(10);
    window.add(6);

    // 5 hits left from the previous window + 6: one must fade out, at 10 hits per 20 seconds
    assert_delta(2.0, window.calculate_time_for_tokens(10, 1), 0.01);
}

#[test]
fn testCalculateTimeForTokensWhenThePreviousWindowDoesNotReleaseEnoughHits() {
    let _clock = time_sensitive();
    let mut window = SlidingWindow::new("foo", 20).unwrap();
    window.add(4);
    sleep(20);
    let mut window = SlidingWindow::create_from_previous_window(&window, 20).unwrap();
    sleep(10);
    window.add(8);

    // 2 hits left from the previous window + 8: getting 3 tokens takes the end of the current window
    assert_delta(10.0, window.calculate_time_for_tokens(10, 3), 0.01);
}

#[test]
fn testUnserializeRejectsObjectInTypedIdProperty() {
    let payload = gadget_payload(
        SlidingWindow::CLASS,
        "Symfony\\Component\\RateLimiter\\Tests\\Policy\\SlidingWindowTestToStringGadget",
        &[
            ("hitCount", Value::Int(0)),
            ("intervalInSeconds", Value::Int(1)),
            ("hitCountForLastWindow", Value::Int(0)),
            ("windowEndAt", Value::Float(0.0)),
        ],
    );

    assert_rejected(&payload);
}

#[test]
fn testGetHitCountIncreasesByExactHitsAdded() {
    let _clock = time_sensitive();
    let mut window = SlidingWindow::new("foo", 10).unwrap();
    window.add(10);

    sleep(19);
    let mut window = SlidingWindow::create_from_previous_window(&window, 10).unwrap();

    let before = window.get_hit_count();
    window.add(10);

    assert_eq!(before + 10, window.get_hit_count());
}
