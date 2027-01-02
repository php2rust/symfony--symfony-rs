//! Upstream: symfony/rate-limiter Tests/Policy/FixedWindowLimiterTest.php
//!
//! PHPUnit group `time-sensitive`: each test mocks the clock.

use std::sync::Arc;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::clock::{sleep, usleep};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use php2rs_rustfony_rate_limiter::policy::calendar_aligned_window::CalendarAlignedWindow;
use php2rs_rustfony_rate_limiter::policy::fixed_window_limiter::FixedWindowLimiter;
use php2rs_rustfony_rate_limiter::policy::window::Window;
use php2rs_rustfony_rate_limiter::state_classes::StateClasses;
use php2rs_rustfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use php2rs_rustfony_rate_limiter::storage::storage_interface::StorageInterface;
use php2rs_rustfony_rate_limiter::util::time_util;
use php2rs_rustfony_rate_limiter::{
    LimiterInterface, LimiterStateInterface, RateLimit, State, php,
};

use crate::support::{
    DummyWindow, assert_delta, assert_error, date, date_in, interval, seconds, shared, storage,
    time_sensitive, with_clock_mock,
};

const INVALID_INTERVAL: &str =
    "Symfony\\Component\\RateLimiter\\Exception\\InvalidIntervalException";

fn create_limiter(storage: &Arc<InMemoryStorage>, duration: &str) -> FixedWindowLimiter {
    limiter(storage, 10, duration)
}

fn limiter(storage: &Arc<InMemoryStorage>, limit: i64, duration: &str) -> FixedWindowLimiter {
    FixedWindowLimiter::new("test", limit, interval(duration), shared(storage), None).unwrap()
}

/// `new FixedWindowLimiter('cal', $limit, new \DateInterval($interval),
/// $this->storage, null, $anchor)`.
fn calendar(
    storage: &Arc<InMemoryStorage>,
    limit: i64,
    duration: &str,
    anchor: &DateTimeImmutable,
) -> FixedWindowLimiter {
    FixedWindowLimiter::new(
        "cal",
        limit,
        interval(duration),
        shared(storage),
        Some(anchor.clone()),
    )
    .unwrap()
}

/// `(float) $date->getTimestamp()`.
fn timestamp(date: &DateTimeImmutable) -> f64 {
    php::float(date.get_timestamp())
}

#[track_caller]
fn assert_between(value: i64, from: f64, to: f64) {
    let value = php::float(value);
    assert!(value >= from, "{value} < {from}");
    assert!(value < to, "{value} >= {to}");
}

#[test]
fn testConsume() {
    let _clock = time_sensitive();
    let storage = storage();
    let now = php::microtime();
    let limiter = create_limiter(&storage, "PT1M");

    // fill 9 tokens in 45 seconds
    for _ in 0..9 {
        limiter.consume(1).unwrap();
        sleep(5);
    }

    let rate_limit = limiter.consume(1).unwrap();
    assert_eq!(10, rate_limit.get_limit());
    assert!(rate_limit.is_accepted());
    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(10, rate_limit.get_limit());
    // Window ends after 1 minute
    assert_between(
        rate_limit.get_retry_after().get_timestamp(),
        now + 60.0,
        now + 61.0,
    );
}

/// `$rateLimit->getResetAt()->getTimestamp()`.
fn reset_at(rate_limit: &RateLimit) -> i64 {
    rate_limit.get_reset_at().unwrap().get_timestamp()
}

#[test]
fn testResetTimeStaysConstantWithinWindow() {
    let _clock = time_sensitive();
    let storage = storage();
    let now = php::microtime();
    let limiter = limiter(&storage, 5, "PT1M");

    // pinned to the window's end for every call within it, accepted or not
    for _ in 0..6 {
        let rate_limit = limiter.consume(1).unwrap();
        assert_eq!(php::int((now + 60.0).ceil()), reset_at(&rate_limit));
    }
}

#[test]
fn testResetTimeIsNotBeforeTheWindowEnds() {
    let storage = storage();
    let limiter = create_limiter(&storage, "PT1M");
    let reset_at = {
        let _clock = with_clock_mock(1_729_990_780.75);
        limiter.consume(5).unwrap();
        sleep(30);

        reset_at(&limiter.consume(1).unwrap())
    };

    let _clock = with_clock_mock(php::float(reset_at));
    assert_eq!(10, limiter.consume(0).unwrap().get_remaining_tokens());
}

#[test]
fn testResetTimeIsNowOnceTheWindowHasEnded() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, "PT1M");
    limiter.consume(5).unwrap();
    sleep(30);
    limiter.consume(1).unwrap();
    sleep(40);

    assert_eq!(php::time(), reset_at(&limiter.consume(0).unwrap()));
}

#[test]
fn testCalendarAnchorResetTimeBoundedToPeriodEnd() {
    let _clock = with_clock_mock(timestamp(&date("2026-05-10 12:00:00")));
    let storage = storage();
    let limiter = calendar(&storage, 3, "P1M", &date("2024-01-05 00:00:00"));

    let rate_limit = limiter.consume(1).unwrap();
    assert!(rate_limit.is_accepted());
    // 1 of 3 tokens used, so resetAt is the period's end
    assert_eq!(
        date("2026-06-05 00:00:00").get_timestamp(),
        reset_at(&rate_limit)
    );
}

#[test]
fn testConsumeLastToken() {
    let _clock = time_sensitive();
    let storage = storage();
    let now = php::microtime();
    let limiter = create_limiter(&storage, "PT1M");
    limiter.consume(9).unwrap();

    let rate_limit = limiter.consume(1).unwrap();
    assert_eq!(0, rate_limit.get_remaining_tokens());
    assert!(rate_limit.is_accepted());
    assert_between(
        rate_limit.get_retry_after().get_timestamp(),
        now + 60.0,
        now + 61.0,
    );
}

/// `provideConsumeOutsideInterval()`.
const CONSUME_OUTSIDE_INTERVAL: [&str; 5] = ["PT15S", "PT1M", "PT1H", "P1M", "P1Y"];

#[test]
fn testConsumeOutsideInterval() {
    for duration in CONSUME_OUTSIDE_INTERVAL {
        let _clock = time_sensitive();
        let storage = storage();
        let limiter = create_limiter(&storage, duration);

        // start window...
        limiter.consume(1).unwrap();
        // ...add a max burst, 5 seconds before the end of the window...
        sleep(time_util::date_interval_to_seconds(&interval(duration)).unwrap() - 5);
        limiter.consume(9).unwrap();
        // ...try bursting again at the start of the next window, 10 seconds later
        sleep(10);
        let rate_limit = limiter.consume(10).unwrap();
        assert_eq!(0, rate_limit.get_remaining_tokens(), "{duration}");
        assert!(rate_limit.is_accepted(), "{duration}");
    }
}

#[test]
fn testReserveOutsideWindow() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, "PT1M");

    // initial reserve
    limiter.reserve(10, None).unwrap();

    // Reserve the first window and the second window
    let first_reservation = limiter.reserve(10, None).unwrap();
    let second_reservation = limiter.reserve(10, None).unwrap();

    assert!(!first_reservation.get_rate_limit().is_accepted());
    assert!(!second_reservation.get_rate_limit().is_accepted());
    assert_eq!(60.0, first_reservation.get_wait_duration().ceil());
    assert_eq!(120.0, second_reservation.get_wait_duration().ceil());
}

#[test]
fn testReservePartiallyFilledWindow() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, "PT1M");

    limiter.reserve(10, None).unwrap();
    let first = limiter.reserve(5, None).unwrap();
    let second = limiter.reserve(3, None).unwrap();
    let third = limiter.reserve(5, None).unwrap();

    assert_eq!(60.0, first.get_wait_duration().ceil());
    // 3 more tokens still fit in the second window (5 + 3 = 8 <= 10)
    assert_eq!(60.0, second.get_wait_duration().ceil());
    // these 5 tokens overflow into the third window (8 + 5 = 13 > 10)
    assert_eq!(120.0, third.get_wait_duration().ceil());
}

#[test]
fn testReserveExactlyAvailable() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, "PT1S");

    assert_eq!(0.0, limiter.reserve(5, None).unwrap().get_wait_duration());
    assert_eq!(0.0, limiter.reserve(5, None).unwrap().get_wait_duration());
    assert_eq!(1.0, limiter.reserve(5, None).unwrap().get_wait_duration());
}

#[test]
fn testWaitIntervalOnConsumeOverLimit() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, "PT1M");

    // initial consume
    limiter.consume(8).unwrap();
    // consumer over the limit
    let rate_limit = limiter.consume(4).unwrap();

    let start = php::microtime();
    rate_limit.wait(); // wait 1 minute
    assert_delta(start + 60.0, php::microtime(), 1.0);
}

#[test]
fn testWrongWindowFromCache() {
    let _clock = time_sensitive();
    let storage = storage();
    storage.save(&DummyWindow::state()).unwrap();
    let limiter = create_limiter(&storage, "PT1M");
    let rate_limit = limiter.consume(1).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(9, rate_limit.get_remaining_tokens());
}

#[test]
fn testWindowResilientToTimeShifting() {
    let _clock = time_sensitive();
    let server_one_clock = php::microtime() - 1.0;
    let server_two_clock = php::microtime() + 1.0;
    let window = Window::new("id", 300, 100, Some(server_two_clock));
    assert_eq!(100, window.get_available_tokens(server_two_clock));
    assert_eq!(100, window.get_available_tokens(server_one_clock));

    let window = Window::new("id", 300, 100, Some(server_one_clock));
    assert_eq!(100, window.get_available_tokens(server_two_clock));
    assert_eq!(100, window.get_available_tokens(server_one_clock));
}

#[test]
fn testWindowCarriesOverReservedTokensAfterReset() {
    let _clock = time_sensitive();
    let now = php::microtime();
    let mut window = Window::new("id", 10, 10, Some(now));

    // 15 hits = 5 borrowed from the next window
    window.add(15, Some(now));
    assert_eq!(15, window.get_hit_count());

    // After one window has elapsed, the 5-token debt must remain instead of being zeroed out
    window.add(0, Some(now + 11.0));
    assert_eq!(5, window.get_hit_count());

    // A second elapsed window clears the remaining debt
    window.add(0, Some(now + 22.0));
    assert_eq!(0, window.get_hit_count());
}

#[test]
fn testWindowClearsLargeDebtWhenManyWindowsElapse() {
    let _clock = time_sensitive();
    let now = php::microtime();
    let mut window = Window::new("id", 10, 10, Some(now));

    // 25 hits = 2 full windows of debt + 5
    window.add(25, Some(now));
    assert_eq!(25, window.get_hit_count());

    // 35s later, three windows have elapsed (3 * 10 = 30 tokens recovered)
    window.add(0, Some(now + 35.0));
    assert_eq!(0, window.get_hit_count());
}

#[test]
fn testWindowAvailableTokensAccountsForCarriedDebt() {
    let _clock = time_sensitive();
    let now = php::microtime();
    let mut window = Window::new("id", 10, 10, Some(now));

    // 15 hits = 5 borrowed from the next window
    window.add(15, Some(now));

    // Inside the current window, 0 tokens are available
    assert_eq!(-5, window.get_available_tokens(now));

    // After one window has elapsed, only 5 tokens are free (debt subtracted)
    assert_eq!(5, window.get_available_tokens(now + 11.0));

    // After two windows, all 10 tokens are free
    assert_eq!(10, window.get_available_tokens(now + 22.0));
}

#[test]
fn testReservedTokensCarryAcrossWindowBoundaryViaStorage() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = limiter(&storage, 10, "PT10S");

    // Window 1: A consumes 8, B reserves 7 — borrows 5 tokens from window 2
    assert_delta(
        0.0,
        limiter.reserve(8, None).unwrap().get_wait_duration(),
        1.0,
    );
    assert_delta(
        10.0,
        limiter.reserve(7, None).unwrap().get_wait_duration(),
        1.0,
    );

    // Cross the window boundary while staying idle. The storage entry must
    // outlive the bare interval so the carried 5-token debt persists.
    sleep(11);

    // Only 5 fresh tokens should be available in window 2 — consuming 6 must throttle
    assert!(!limiter.consume(6).unwrap().is_accepted());

    // Consuming exactly 5 must succeed and leave the window full
    let rate_limit = limiter.consume(5).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(0, rate_limit.get_remaining_tokens());
}

#[test]
fn testWindowExpirationGrowsWithCarriedDebt() {
    let _clock = time_sensitive();
    let now = php::microtime();
    let mut window = Window::new("id", 10, 10, Some(now));

    // No hits yet — TTL is one interval, just to cover the current window
    assert_eq!(Some(10), window.get_expiration_time());

    // 15 hits = 5 debt; entry must outlive 1 extra interval to carry it forward
    window.add(15, Some(now));
    assert_eq!(Some(20), window.get_expiration_time());

    // 25 hits = 15 debt; needs 2 extra intervals
    let mut window = Window::new("id", 10, 10, Some(now));
    window.add(25, Some(now));
    assert_eq!(Some(30), window.get_expiration_time());
}

#[test]
fn testLoweredLimitIsAppliedToStoredWindow() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter_of_20 = limiter(&storage, 20, "PT1M");
    limiter_of_20.consume(5).unwrap();
    sleep(30);
    limiter_of_20.consume(10).unwrap();

    let limiter = create_limiter(&storage, "PT1M");
    assert!(!limiter.consume(1).unwrap().is_accepted());

    sleep(31);

    assert!(limiter.consume(10).unwrap().is_accepted());
    assert!(!limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testLoweredLimitKeepsReservationDebt() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter_of_20 = limiter(&storage, 20, "PT1M");
    limiter_of_20.reserve(20, None).unwrap();
    limiter_of_20.reserve(20, None).unwrap();

    let limiter = create_limiter(&storage, "PT1M");
    assert_eq!(120.0, limiter.reserve(1, None).unwrap().get_wait_duration());
    assert_eq!(
        180.0,
        limiter.reserve(10, None).unwrap().get_wait_duration()
    );
}

#[test]
fn testRaisedLimitKeepsReservationDebt() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter_of_10 = create_limiter(&storage, "PT1M");
    limiter_of_10.reserve(10, None).unwrap();
    limiter_of_10.reserve(10, None).unwrap();
    limiter_of_10.reserve(5, None).unwrap();

    let limiter = limiter(&storage, 20, "PT1M");
    assert_eq!(120.0, limiter.reserve(1, None).unwrap().get_wait_duration());

    sleep(121);

    assert_eq!(14, limiter.consume(0).unwrap().get_remaining_tokens());
}

#[test]
fn testChangedIntervalIsAppliedToStoredWindow() {
    let _clock = time_sensitive();
    let storage = storage();
    limiter(&storage, 10, "PT1H").consume(10).unwrap();

    let limiter = create_limiter(&storage, "PT1M");
    assert!(!limiter.consume(1).unwrap().is_accepted());

    sleep(61);

    assert!(limiter.consume(10).unwrap().is_accepted());
}

#[test]
fn testPeekConsume() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, "PT1M");

    limiter.consume(9).unwrap();

    // peek by consuming 0 tokens twice (making sure peeking doesn't claim a token)
    for _ in 0..2 {
        let rate_limit = limiter.consume(0).unwrap();
        assert_eq!(10, rate_limit.get_limit());
        assert!(rate_limit.is_accepted());
        // assertEquals(createFromFormat('U', floor(microtime(true))), ...)
        assert_eq!(
            php::microtime().floor(),
            php::seconds_of(rate_limit.get_retry_after())
        );
    }

    limiter.consume(1).unwrap();

    let rate_limit = limiter.consume(0).unwrap();
    assert_eq!(0, rate_limit.get_remaining_tokens());
    assert!(rate_limit.is_accepted());
    let now = php::microtime();
    assert_between(
        rate_limit.get_retry_after().get_timestamp(),
        now + 60.0,
        now + 61.0,
    );
}

#[test]
fn testNegativeConsume() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, "PT1M");

    // negative consume without previous hits should have no effect
    let rate_limit = limiter.consume(-1).unwrap();
    assert_eq!(10, rate_limit.get_remaining_tokens());

    limiter.consume(10).unwrap();

    for i in 1..=3 {
        let rate_limit = limiter.consume(-1).unwrap();
        assert_eq!(i, rate_limit.get_remaining_tokens());
        assert!(rate_limit.is_accepted());
    }
}

#[test]
fn testCalendarAnchorMonthlyOnTheFifth() {
    // Anchor on the 5th of the month
    let anchor = date("2024-01-05 00:00:00");

    // Pretend "now" is 2026-05-10 — past the anchor by ~28 months
    let _clock = with_clock_mock(seconds(&date("2026-05-10 12:00:00")));
    let storage = storage();

    let limiter = calendar(&storage, 3, "P1M", &anchor);

    assert!(limiter.consume(1).unwrap().is_accepted());
    assert!(limiter.consume(1).unwrap().is_accepted());
    assert!(limiter.consume(1).unwrap().is_accepted());
    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());

    // The retry-after must point to the next 5th (2026-06-05 00:00:00 UTC), not "now + 1 month"
    assert_eq!(
        date("2026-06-05 00:00:00").get_timestamp(),
        rate_limit.get_retry_after().get_timestamp()
    );
}

#[test]
fn testCalendarAnchorResetsAtPeriodBoundary() {
    let anchor = date("2024-01-05 00:00:00");

    let clock = with_clock_mock(seconds(&date("2026-05-10 12:00:00")));
    let storage = storage();

    let limiter = calendar(&storage, 2, "P1M", &anchor);

    limiter.consume(2).unwrap();
    assert!(!limiter.consume(1).unwrap().is_accepted());

    // Jump past the next anchor (5th of June)
    drop(clock);
    let _clock = with_clock_mock(seconds(&date("2026-06-05 00:00:01")));

    let rate_limit = limiter.consume(1).unwrap();
    assert!(rate_limit.is_accepted());
    assert_eq!(1, rate_limit.get_remaining_tokens());
}

#[test]
fn testCalendarAnchorInTheFuture() {
    let anchor = date("2030-01-01 00:00:00");

    let _clock = with_clock_mock(seconds(&date("2026-05-10 12:00:00")));
    let storage = storage();

    let limiter = calendar(&storage, 1, "P1Y", &anchor);

    limiter.consume(1).unwrap();
    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());

    // The current period ends at 2027-01-01 (anchor stepped backward by years until containing now)
    assert_eq!(
        date("2027-01-01 00:00:00").get_timestamp(),
        rate_limit.get_retry_after().get_timestamp()
    );
}

#[test]
fn testCalendarAnchorNegativeConsumeClampsAtZero() {
    let anchor = date("2024-01-05 00:00:00");

    let _clock = with_clock_mock(seconds(&date("2026-05-10 12:00:00")));
    let storage = storage();

    let limiter = calendar(&storage, 5, "P1M", &anchor);

    // Negative consume on a fresh window must not push remaining tokens above the limit
    let rate_limit = limiter.consume(-1).unwrap();
    assert_eq!(5, rate_limit.get_remaining_tokens());

    limiter.consume(3).unwrap();
    for _ in 3..=5 {
        let rate_limit = limiter.consume(-1).unwrap();
        assert!(rate_limit.get_remaining_tokens() <= 5);
        assert!(rate_limit.is_accepted());
    }

    // Counter must stay clamped: further negative consumes do not exceed the limit
    let rate_limit = limiter.consume(-1).unwrap();
    assert_eq!(5, rate_limit.get_remaining_tokens());
}

/// `provideCalendarReservationPeriods()`.
const CALENDAR_RESERVATION_PERIODS: [(&str, &str, &str, [&str; 3]); 5] = [
    (
        "months",
        "2026-01-01 UTC",
        "P1M",
        ["2026-02-01", "2026-03-01", "2026-04-01"],
    ),
    (
        "daylight saving",
        "2026-03-05 America/New_York",
        "P1M",
        ["2026-04-05", "2026-05-05", "2026-06-05"],
    ),
    (
        "years",
        "2024-01-01 UTC",
        "P1Y",
        ["2025-01-01", "2026-01-01", "2027-01-01"],
    ),
    (
        "compound interval",
        "2026-01-01 UTC",
        "P1M1D",
        ["2026-02-02", "2026-03-03", "2026-04-04"],
    ),
    (
        "month end",
        "2024-01-31 UTC",
        "P1M",
        ["2024-03-02", "2024-04-02", "2024-05-02"],
    ),
];

#[test]
fn testCalendarReservationsUseSuccessivePeriods() {
    for (name, anchor, duration, dates) in CALENDAR_RESERVATION_PERIODS {
        let anchor = date(anchor);
        let _clock = with_clock_mock(seconds(&anchor));
        let storage = storage();
        let limiter = calendar(&storage, 1, duration, &anchor);
        limiter.consume(1).unwrap();

        for expected in dates {
            let expected = DateTimeImmutable::new(expected, Some(&anchor.get_timezone())).unwrap();
            let reservation = limiter.reserve(1, None).unwrap();

            assert_eq!(
                timestamp(&expected),
                reservation.get_time_to_act(),
                "{name}"
            );
            assert_eq!(
                expected.get_timestamp(),
                reservation
                    .get_rate_limit()
                    .get_retry_after()
                    .get_timestamp(),
                "{name}"
            );
        }
    }
}

/// `provideCalendarReservationCarryOver()`.
const CALENDAR_RESERVATION_CARRY_OVER: [(&str, &str, i64); 3] = [
    ("next period", "2026-02-01 UTC", -5),
    ("multiple elapsed periods", "2026-03-01 UTC", 5),
    ("all reservations elapsed", "2026-04-01 UTC", 10),
];

#[test]
fn testCalendarReservationsSurvivePeriodBoundaries() {
    for (name, now, remaining_tokens) in CALENDAR_RESERVATION_CARRY_OVER {
        let anchor = date("2026-01-01 UTC");
        let clock = with_clock_mock(seconds(&date("2026-01-15 UTC")));
        let storage = storage();
        let limiter = calendar(&storage, 10, "P1M", &anchor);
        limiter.consume(8).unwrap();
        limiter.reserve(7, None).unwrap();
        limiter.reserve(10, None).unwrap();

        drop(clock);
        let _clock = with_clock_mock(seconds(&date(now)));

        assert_eq!(
            remaining_tokens,
            limiter.consume(0).unwrap().get_remaining_tokens(),
            "{name}"
        );
        assert_eq!(
            remaining_tokens > 0,
            limiter.consume(1).unwrap().is_accepted(),
            "{name}"
        );
    }
}

#[test]
fn testCalendarReservationsFillRemainingCapacity() {
    let anchor = date("2026-01-01 UTC");
    let _clock = with_clock_mock(seconds(&anchor));
    let storage = storage();
    let limiter = calendar(&storage, 10, "P1M", &anchor);
    limiter.consume(10).unwrap();

    assert_eq!(
        timestamp(&date("2026-02-01 UTC")),
        limiter.reserve(5, None).unwrap().get_time_to_act()
    );
    assert_eq!(
        timestamp(&date("2026-02-01 UTC")),
        limiter.reserve(3, None).unwrap().get_time_to_act()
    );
    assert_eq!(
        timestamp(&date("2026-03-01 UTC")),
        limiter.reserve(5, None).unwrap().get_time_to_act()
    );
}

#[test]
fn testCalendarReservationsRespectMaximumWait() {
    let anchor = date("2026-01-01 UTC");
    let _clock = with_clock_mock(seconds(&anchor));
    let storage = storage();
    let limiter = calendar(&storage, 1, "P1M", &anchor);
    limiter.consume(1).unwrap();
    limiter.reserve(1, None).unwrap();

    assert_error(
        limiter.reserve(1, Some(40.0 * 86400.0)),
        "Symfony\\Component\\RateLimiter\\Exception\\MaxWaitDurationExceededException",
        "",
    );
}

/// `provideCalendarReservationsBeforeFutureAnchor()`.
const CALENDAR_RESERVATIONS_BEFORE_FUTURE_ANCHOR: [(&str, &str, &str, [&str; 4]); 2] = [
    (
        "month end",
        "2026-03-31 UTC",
        "P1M",
        ["2026-02-03", "2026-03-03", "2026-03-31", "2026-05-01"],
    ),
    (
        "compound interval",
        "2026-06-10 UTC",
        "P1M15D",
        ["2026-01-26", "2026-03-10", "2026-04-25", "2026-06-10"],
    ),
];

#[test]
fn testCalendarReservationsBeforeFutureAnchor() {
    for (name, anchor, duration, dates) in CALENDAR_RESERVATIONS_BEFORE_FUTURE_ANCHOR {
        let clock = with_clock_mock(seconds(&date("2026-01-15 UTC")));
        let storage = storage();
        let limiter = calendar(&storage, 1, duration, &date(anchor));
        limiter.consume(1).unwrap();

        for expected in dates {
            let expected = date_in(expected, "UTC");
            assert_eq!(
                timestamp(&expected),
                limiter.reserve(1, None).unwrap().get_time_to_act(),
                "{name}"
            );
        }

        drop(clock);
        let _clock = with_clock_mock(seconds(&date_in(dates[1], "UTC")));
        assert!(!limiter.consume(1).unwrap().is_accepted(), "{name}");
    }
}

#[test]
fn testCalendarReservationsRestorePreviousState() {
    let anchor = date("2026-03-05 America/New_York");
    let _clock = with_clock_mock(seconds(&anchor));
    let storage = storage();
    // newInstanceWithoutConstructor() + __unserialize()
    let mut data = PhpArray::new();
    data.insert("i", Value::String("cal".into()));
    data.insert("m", Value::Int(1));
    data.insert("h", Value::Int(2));
    data.insert("s", Value::String("2026-03-05T00:00:00-05:00".into()));
    data.insert("e", Value::String("2026-04-05T00:00:00-04:00".into()));
    let window = CalendarAlignedWindow::unserialize(&data).unwrap();
    storage.save(&(Arc::new(window) as State)).unwrap();

    let limiter = calendar(&storage, 1, "P1M", &anchor);

    assert_eq!(
        timestamp(&date("2026-05-05 America/New_York")),
        limiter.reserve(1, None).unwrap().get_time_to_act()
    );
}

/// php-date does not parse zone abbreviations, so "01:30 EST" and
/// "01:45 EDT" are written with their offsets (the same instants).
#[test]
fn testCalendarPeriodEndingInRepeatedDstHourSurvivesStorage() {
    let anchor = date("2024-12-03 01:30 America/New_York");
    let period_end = date("2024-11-03 01:30 -05:00");
    let clock = with_clock_mock(seconds(&date("2024-10-15 UTC")));
    let storage = storage();
    let limiter = calendar(&storage, 1, "P1M", &anchor);
    limiter.consume(1).unwrap();

    drop(clock);
    let _clock = with_clock_mock(seconds(&date("2024-11-03 01:45 -04:00")));
    let rate_limit = limiter.consume(1).unwrap();

    assert!(!rate_limit.is_accepted());
    assert_eq!(
        period_end.get_timestamp(),
        rate_limit.get_retry_after().get_timestamp()
    );
    assert_eq!(
        timestamp(&period_end),
        limiter.reserve(1, None).unwrap().get_time_to_act()
    );
}

#[test]
fn testCalendarAlignedWindowSerializationRoundTrip() {
    let _clock = time_sensitive();
    let mut window = CalendarAlignedWindow::new(
        "cal-key",
        7,
        date("2024-01-05 00:00:00"),
        date("2024-02-05 00:00:00"),
        interval("P1M"),
    );
    window.add(3);

    let data = serialize(&Value::Object(Arc::new(window.clone()) as State as _));
    let restored = StateClasses::new().unserialize(data.as_bytes()).unwrap();

    // assertInstanceOf(CalendarAlignedWindow::class, $restored)
    let object: &dyn PhpObject = &*restored;
    let restored = object.downcast_ref::<CalendarAlignedWindow>().unwrap();
    assert_eq!("cal-key", restored.get_id());
    assert_eq!(3, restored.get_hit_count());
    assert_eq!(4, restored.get_available_tokens(php::microtime()));
    assert_eq!(
        window.get_period_start().get_timestamp(),
        restored.get_period_start().get_timestamp()
    );
    assert_eq!(
        window.get_period_end().get_timestamp(),
        restored.get_period_end().get_timestamp()
    );
}

/// Rust has no mutable `\DateTime`: `createFromMutable()` gives the same
/// immutable date, so the anchor is built directly.
#[test]
fn testCalendarAnchorAcceptsMutableDateTime() {
    let anchor = date("2024-01-05 00:00:00");

    let _clock = with_clock_mock(seconds(&date("2026-05-10 12:00:00")));
    let storage = storage();

    let limiter = calendar(&storage, 1, "P1M", &anchor);

    assert!(limiter.consume(1).unwrap().is_accepted());
    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(
        date("2026-06-05 00:00:00").get_timestamp(),
        rate_limit.get_retry_after().get_timestamp()
    );
}

#[test]
fn testCalendarAnchorEqualToNow() {
    let anchor = date("2026-05-10 12:00:00");

    // "now" matches the anchor exactly
    let _clock = with_clock_mock(seconds(&anchor));
    let storage = storage();

    let limiter = calendar(&storage, 2, "P1M", &anchor);

    limiter.consume(2).unwrap();
    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());

    // Next reset is one full interval after the anchor
    assert_eq!(
        anchor.add(&interval("P1M")).unwrap().get_timestamp(),
        rate_limit.get_retry_after().get_timestamp()
    );
}

#[test]
fn testCalendarAnchorAcrossDstTransition() {
    // Anchor at local midnight on a date before US "spring forward" (March 10, 2024)
    let anchor = date_in("2024-03-05 00:00:00", "America/New_York");

    // "now" sits after the DST transition. Next reset must be 2026-04-05 00:00 New York,
    // i.e. EDT (UTC-04:00), not a fixed offset based on the original EST anchor.
    let _clock = with_clock_mock(seconds(&date_in("2026-03-20 12:00:00", "America/New_York")));
    let storage = storage();

    let limiter = calendar(&storage, 1, "P1M", &anchor);

    limiter.consume(1).unwrap();
    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());

    let expected = date_in("2026-04-05 00:00:00", "America/New_York");
    assert_eq!(
        expected.get_timestamp(),
        rate_limit.get_retry_after().get_timestamp()
    );
}

#[test]
fn testCalendarAnchorRejectsSubMonthInterval() {
    let storage = storage();
    assert_error(
        FixedWindowLimiter::new(
            "cal",
            1,
            interval("PT1M"),
            shared(&storage),
            Some(date("2024-01-01")),
        ),
        "InvalidArgumentException",
        "The \"anchorAt\" option",
    );
}

#[test]
fn testCalendarAnchorRespectsTimezone() {
    let anchor = date_in("2024-01-01 00:00:00", "America/New_York");

    // 2026-01-01 00:00:00 New York = 2026-01-01 05:00:00 UTC
    let _clock = with_clock_mock(seconds(&date("2026-01-01 04:00:00")));
    let storage = storage();

    let limiter = calendar(&storage, 1, "P1Y", &anchor);

    limiter.consume(1).unwrap();
    let rate_limit = limiter.consume(1).unwrap();

    // Period is still 2025 (in NY time it's still 2025-12-31 23:00); next reset = 2026-01-01 00:00 NY = 2026-01-01 05:00 UTC
    assert_eq!(
        DateTimeImmutable::new("2026-01-01 05:00:00", Some(&DateTimeZone::utc()))
            .unwrap()
            .get_timestamp(),
        rate_limit.get_retry_after().get_timestamp()
    );
}

#[test]
fn testLoweredLimitIsAppliedToStoredCalendarWindow() {
    let anchor = date("2026-01-01 UTC");
    let _clock = with_clock_mock(seconds(&date("2026-01-15 UTC")));
    let storage = storage();
    calendar(&storage, 10, "P1M", &anchor).consume(3).unwrap();

    let limiter = calendar(&storage, 2, "P1M", &anchor);
    let rate_limit = limiter.consume(1).unwrap();

    assert!(!rate_limit.is_accepted());
    assert_eq!(0, rate_limit.get_remaining_tokens());
}

#[test]
fn testRaisedLimitIsAppliedToStoredCalendarWindow() {
    let anchor = date("2026-01-01 UTC");
    let _clock = with_clock_mock(seconds(&date("2026-01-15 UTC")));
    let storage = storage();
    calendar(&storage, 2, "P1M", &anchor).consume(2).unwrap();

    let limiter = calendar(&storage, 5, "P1M", &anchor);

    assert_eq!(3, limiter.consume(0).unwrap().get_remaining_tokens());
    assert!(limiter.consume(3).unwrap().is_accepted());
    assert!(!limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testRaisedLimitKeepsCalendarReservations() {
    let anchor = date("2026-01-01 UTC");
    let _clock = with_clock_mock(seconds(&date("2026-01-15 UTC")));
    let storage = storage();
    let limiter_of_2 = calendar(&storage, 2, "P1M", &anchor);
    limiter_of_2.consume(2).unwrap();
    limiter_of_2.reserve(2, None).unwrap();

    let limiter = calendar(&storage, 5, "P1M", &anchor);

    assert!(!limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testConsumeRefusedAtTheEndOfTheWindowDoesNotRecordTheHits() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = create_limiter(&storage, "PT1M");
    limiter.consume(5).unwrap();
    sleep(30);
    limiter.consume(5).unwrap();
    sleep(30);

    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(0, rate_limit.get_remaining_tokens());

    sleep(1);
    assert!(limiter.consume(10).unwrap().is_accepted());
}

#[test]
fn testRetryAfterIsTheEndOfTheWindowRoundedUpToTheSecond() {
    let _clock = with_clock_mock(1_729_990_780.75);
    let storage = storage();
    let limiter = create_limiter(&storage, "PT1M");
    limiter.consume(10).unwrap();

    assert_eq!(
        1_729_990_841,
        limiter
            .consume(1)
            .unwrap()
            .get_retry_after()
            .get_timestamp()
    );

    usleep(30_500_000);
    let rate_limit = limiter.consume(1).unwrap();
    assert!(!rate_limit.is_accepted());
    assert_eq!(1_729_990_841, rate_limit.get_retry_after().get_timestamp());

    rate_limit.wait();
    assert!(limiter.consume(1).unwrap().is_accepted());
}

#[test]
fn testRejectIntervalBelowOneSecond() {
    let storage = storage();
    assert_error(
        FixedWindowLimiter::new("test", 10, interval("PT0S"), shared(&storage), None),
        INVALID_INTERVAL,
        "The interval must be positive integer, \"0\" given.",
    );
}

#[test]
fn testRejectNegativeInterval() {
    let storage = storage();
    let mut interval = interval("PT1S");
    interval.invert = true;

    assert_error(
        FixedWindowLimiter::new("test", 10, interval, shared(&storage), None),
        INVALID_INTERVAL,
        "The interval must be positive integer, \"-1\" given.",
    );
}

#[test]
fn testRejectSubsecondInterval() {
    let storage = storage();
    // \DateInterval::createFromDateString('200 milliseconds')
    let interval = DateInterval {
        microsecond: 200_000,
        ..DateInterval::default()
    };

    assert_error(
        FixedWindowLimiter::new("test", 10, interval, shared(&storage), None),
        INVALID_INTERVAL,
        "The interval must be positive integer, \"0\" given.",
    );
}

#[test]
fn testByteQuotaDoesNotRefillAfterFourGiB() {
    let _clock = time_sensitive();
    let storage = storage();
    let limiter = FixedWindowLimiter::new(
        "bytes",
        4_294_967_296,
        interval("PT1H"),
        shared(&storage),
        None,
    )
    .unwrap();

    assert!(limiter.consume(4_294_967_296).unwrap().is_accepted());
    assert!(!limiter.consume(1).unwrap().is_accepted());
}
