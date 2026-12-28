//! Upstream: symfony/rate-limiter Tests/Policy/RateTest.php

use php2rs_compatibility_tools::date::{date_default_timezone_get, date_default_timezone_set};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_rustfony_rate_limiter::policy::rate::Rate;

use crate::support::{assert_error, default_timezone_lock, interval, with_clock_mock};

/// `provideRate()`.
fn provide_rate() -> Vec<(&'static str, Rate)> {
    vec![
        ("0", Rate::new(interval("PT15S"), 10).unwrap()),
        ("1", Rate::per_second(10).unwrap()),
        ("2", Rate::per_minute(10).unwrap()),
        ("3", Rate::per_hour(10).unwrap()),
        ("4", Rate::per_day(10).unwrap()),
        ("5", Rate::per_month(10).unwrap()),
        ("6", Rate::per_year(10).unwrap()),
    ]
}

#[test]
fn testFromString() {
    for (name, rate) in provide_rate() {
        assert_eq!(
            rate,
            Rate::from_string(&rate.to_string()).unwrap(),
            "data set {name}"
        );
    }
}

#[test]
fn testCalculateTimeForTokensIsCappedOnOverflow() {
    let cases = [
        (
            "product far above the int range",
            Rate::per_hour(1).unwrap(),
            i64::MAX,
        ),
        (
            "product rounding to exactly the int range bound",
            Rate::new(interval("PT10S"), 10).unwrap(),
            i64::MAX,
        ),
        // the token count stays within the int range on 32-bit platforms, only the product exceeds the cap
        (
            "product just above the cap",
            Rate::new(interval("PT2S"), 1).unwrap(),
            1_073_741_824,
        ),
    ];
    for (name, rate, tokens) in cases {
        assert_eq!(
            2_147_483_647,
            rate.calculate_time_for_tokens(tokens).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn testRejectSubsecondInterval() {
    // \DateInterval::createFromDateString('200 milliseconds')
    let milliseconds = DateInterval {
        microsecond: 200_000,
        ..DateInterval::default()
    };
    assert_error(
        Rate::new(milliseconds, 1),
        "Symfony\\Component\\RateLimiter\\Exception\\InvalidIntervalException",
        "The refill interval must be at least one second.",
    );
}

#[test]
fn testRejectZeroRefillAmount() {
    assert_error(
        Rate::new(interval("PT1S"), 0),
        "InvalidArgumentException",
        "The refill amount must be a positive integer, \"0\" given.",
    );
}

#[test]
fn testRejectNegativeRefillAmount() {
    assert_error(
        Rate::new(interval("PT1S"), -1),
        "InvalidArgumentException",
        "The refill amount must be a positive integer, \"-1\" given.",
    );
}

#[test]
fn testCalculateTimeForTokensBelowTheCapIsNotChanged() {
    assert_eq!(
        2_147_483_647,
        Rate::per_second(1)
            .unwrap()
            .calculate_time_for_tokens(2_147_483_647)
            .unwrap()
    );
    assert_eq!(
        3600,
        Rate::per_hour(1)
            .unwrap()
            .calculate_time_for_tokens(1)
            .unwrap()
    );
}

#[test]
fn testCalculateNextTokenAvailabilityAddsTheRefillTimeToNowInTheDefaultTimezone() {
    let _zone = default_timezone_lock();
    // one day before the switch from CEST to CET
    let _clock = with_clock_mock(1_729_936_800.25);
    let original_timezone = date_default_timezone_get();

    date_default_timezone_set("Europe/Paris");
    let availability = Rate::per_day(1)
        .unwrap()
        .calculate_next_token_availability();
    date_default_timezone_set(&original_timezone.get_name());

    assert_eq!(
        "2024-10-27 12:00:00.250000 Europe/Paris",
        availability.unwrap().format("Y-m-d H:i:s.u e")
    );
}
