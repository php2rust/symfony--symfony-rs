//! Upstream: symfony/rate-limiter Tests/RateLimiterFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::date::{date_default_timezone_get, date_default_timezone_set};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_rate_limiter::policy::fixed_window_limiter::FixedWindowLimiter;
use php2rs_rustfony_rate_limiter::policy::no_limiter::NoLimiter;
use php2rs_rustfony_rate_limiter::policy::sliding_window_limiter::SlidingWindowLimiter;
use php2rs_rustfony_rate_limiter::policy::token_bucket_limiter::TokenBucketLimiter;
use php2rs_rustfony_rate_limiter::storage::storage_interface::StorageInterface;
use php2rs_rustfony_rate_limiter::{
    LimiterInterface, RateLimiterFactory, RateLimiterFactoryInterface,
};

use crate::support::{
    assert_error, default_timezone_lock, interval, shared, storage, with_clock_mock,
};

fn config(entries: &[(&str, Value)]) -> PhpArray {
    entries.iter().cloned().collect()
}

/// `assertInstanceOf($expectedClass, $rateLimiter)`.
fn is_a(limiter: &dyn LimiterInterface, class: &str) -> bool {
    let limiter = limiter as &dyn Any;
    match class {
        "TokenBucketLimiter" => limiter.downcast_ref::<TokenBucketLimiter>().is_some(),
        "FixedWindowLimiter" => limiter.downcast_ref::<FixedWindowLimiter>().is_some(),
        "SlidingWindowLimiter" => limiter.downcast_ref::<SlidingWindowLimiter>().is_some(),
        "NoLimiter" => limiter.downcast_ref::<NoLimiter>().is_some(),
        _ => false,
    }
}

/// `validConfigProvider()`.
fn valid_config_provider() -> Vec<(&'static str, PhpArray)> {
    vec![
        (
            "TokenBucketLimiter",
            config(&[
                ("policy", "token_bucket".into()),
                ("id", "test".into()),
                ("limit", 5.into()),
                ("rate", config(&[("interval", "5 seconds".into())]).into()),
            ]),
        ),
        (
            "FixedWindowLimiter",
            config(&[
                ("policy", "fixed_window".into()),
                ("id", "test".into()),
                ("limit", 5.into()),
                ("interval", "5 seconds".into()),
            ]),
        ),
        (
            "FixedWindowLimiter",
            config(&[
                ("policy", "fixed_window".into()),
                ("id", "test".into()),
                ("limit", 10.into()),
                ("interval", "1 month".into()),
                ("anchor_at", "2024-01-05 00:00:00 UTC".into()),
            ]),
        ),
        (
            "SlidingWindowLimiter",
            config(&[
                ("policy", "sliding_window".into()),
                ("id", "test".into()),
                ("limit", 5.into()),
                ("interval", "5 seconds".into()),
            ]),
        ),
        (
            "NoLimiter",
            config(&[("policy", "no_limit".into()), ("id", "test".into())]),
        ),
        // fixed_window with a DateInterval
        (
            "FixedWindowLimiter",
            config(&[
                ("policy", "fixed_window".into()),
                ("id", "test".into()),
                ("limit", 5.into()),
                ("interval", Value::new_object(interval("PT5S"))),
            ]),
        ),
        // sliding_window with a DateInterval
        (
            "SlidingWindowLimiter",
            config(&[
                ("policy", "sliding_window".into()),
                ("id", "test".into()),
                ("limit", 5.into()),
                ("interval", Value::new_object(interval("PT5S"))),
            ]),
        ),
        // token_bucket with a DateInterval
        (
            "TokenBucketLimiter",
            config(&[
                ("policy", "token_bucket".into()),
                ("id", "test".into()),
                ("limit", 5.into()),
                (
                    "rate",
                    config(&[("interval", Value::new_object(interval("PT5S")))]).into(),
                ),
            ]),
        ),
    ]
}

#[test]
fn testValidConfig() {
    for (expected_class, config) in valid_config_provider() {
        let storage = storage();
        let factory = RateLimiterFactory::new(&config, shared(&storage)).unwrap();
        let rate_limiter = factory.create(Some("key")).unwrap();
        assert!(is_a(&*rate_limiter, expected_class), "{expected_class}");
    }
}

#[test]
fn testInvalidConfig() {
    // invalidConfigProvider()
    let cases = [(
        "Symfony\\Component\\OptionsResolver\\Exception\\MissingOptionsException",
        config(&[("policy", "token_bucket".into())]),
    )];
    for (exception_class, config) in cases {
        let storage = storage();
        assert_error(
            RateLimiterFactory::new(&config, shared(&storage)),
            exception_class,
            "",
        );
    }
}

#[test]
fn testAnchorAtUnparseableStringThrowsInvalidArgumentException() {
    let storage = storage();
    assert_error(
        RateLimiterFactory::new(
            &config(&[
                ("policy", "fixed_window".into()),
                ("id", "test".into()),
                ("limit", 5.into()),
                ("interval", "1 month".into()),
                ("anchor_at", "not a date".into()),
            ]),
            shared(&storage),
        ),
        "InvalidArgumentException",
        "Cannot parse \"anchor_at\" value \"not a date\".",
    );
}

#[test]
fn testAnchorAtTimezoneLessStringDefaultsToUtc() {
    let _lock = default_timezone_lock();
    let original_timezone = date_default_timezone_get();
    // A non-UTC default timezone would shift the anchor's UTC timestamp if it leaked through
    date_default_timezone_set("Asia/Tokyo");

    let storage = storage();
    let factory_utc = RateLimiterFactory::new(
        &config(&[
            ("policy", "fixed_window".into()),
            ("id", "test".into()),
            ("limit", 5.into()),
            ("interval", "1 month".into()),
            ("anchor_at", "2024-01-05 00:00:00".into()),
        ]),
        shared(&storage),
    );

    let factory_explicit = RateLimiterFactory::new(
        &config(&[
            ("policy", "fixed_window".into()),
            ("id", "test".into()),
            ("limit", 5.into()),
            ("interval", "1 month".into()),
            ("anchor_at", "2024-01-05 00:00:00 UTC".into()),
        ]),
        shared(&storage),
    );
    date_default_timezone_set(&original_timezone.get_name());

    // $reflection->getValue($factory)['anchor_at']->getTimestamp()
    assert_eq!(
        factory_explicit
            .unwrap()
            .anchor_at()
            .unwrap()
            .get_timestamp(),
        factory_utc.unwrap().anchor_at().unwrap().get_timestamp()
    );
}

#[test]
fn testAnchorAtRejectedOnNonFixedWindow() {
    let storage = storage();
    assert_error(
        RateLimiterFactory::new(
            &config(&[
                ("policy", "sliding_window".into()),
                ("id", "test".into()),
                ("limit", 5.into()),
                ("interval", "5 seconds".into()),
                ("anchor_at", "2024-01-05 00:00:00 UTC".into()),
            ]),
            shared(&storage),
        ),
        "LogicException",
        "The \"anchor_at\" option is only supported with the \"fixed_window\" policy.",
    );
}

/// `#[Group('time-sensitive')]`.
#[test]
fn testExpirationTimeCalculationWhenUsingDefaultTimezoneRomeWithIntervalAfterCETChange() {
    let _lock = default_timezone_lock();
    let original_timezone = date_default_timezone_get();
    // Timestamp for 'Sun 27 Oct 2024 12:59:40 AM UTC' that's just 20 seconds before switch CEST->CET
    let _clock = with_clock_mock(1_729_990_780.0);

    // This is a prerequisite for the bug to happen
    date_default_timezone_set("Europe/Rome");

    let storage = storage();
    let factory = RateLimiterFactory::new(
        &config(&[
            ("id", "id_1".into()),
            ("policy", "fixed_window".into()),
            ("limit", 30.into()),
            ("interval", "21 seconds".into()),
        ]),
        Arc::clone(&storage) as Arc<dyn StorageInterface>,
    );
    let expiration_time = factory.map(|factory| {
        let rate_limiter = factory.create(Some("key")).unwrap();
        rate_limiter.consume(1).unwrap();
        let limiter_state = storage.fetch("id_1-key").unwrap().unwrap();
        limiter_state.get_expiration_time()
    });
    date_default_timezone_set(&original_timezone.get_name());

    // As expected the expiration is equal to the interval we defined
    assert_eq!(Some(21), expiration_time.unwrap());
}
