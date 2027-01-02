//! Upstream: symfony/pushy-notifier Tests/PushyOptionsTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_pushy_notifier::{InterruptionLevel, PushyOptions};
use symfony_clock::MockClock;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

const INVALID_ARGUMENT: &str = "Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException";

#[test]
fn testPushyOptions() {
    // the global clock that the other tests mock
    let _guard = ClockSensitiveTrait::before_test();
    let schedule = php2rs_compatibility_tools::value::clock::time() + 3600;
    let options = PushyOptions::default()
        .to("device")
        .collapse_key("key")
        .unwrap()
        .schedule(schedule)
        .unwrap()
        .badge(1)
        .interruption_level(InterruptionLevel::TimeSensitive)
        .body("Hello world!")
        .content_available(false)
        .mutable_content(true)
        .ttl(3600)
        .unwrap()
        .thread_id(123);

    assert_same_array(
        PhpArray::from_iter([
            ("to", Value::from("device")),
            ("collapse_key", Value::from("key")),
            ("schedule", Value::Int(schedule)),
            (
                "notification",
                Value::Array(PhpArray::from_iter([
                    ("badge", Value::Int(1)),
                    ("interruption_level", Value::from("time-sensitive")),
                    ("body", Value::from("Hello world!")),
                    ("thread_id", Value::Int(123)),
                ])),
            ),
            ("content_available", Value::Bool(false)),
            ("mutable_content", Value::Bool(true)),
            ("time_to_live", Value::Int(3600)),
        ]),
        options.to_array(),
    );
}

#[test]
fn testTimeToLiveTooBig() {
    let error = PushyOptions::default().ttl(86_400 * 400).unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT));
    assert!(
        error
            .message()
            .contains("Pushy notification time to live cannot exceed 365 days.")
    );
}

#[test]
fn testScheduleTooBig() {
    // the global clock that the other tests mock
    let _guard = ClockSensitiveTrait::before_test();
    let error = PushyOptions::default()
        .schedule(php2rs_compatibility_tools::value::clock::time() + 86_400 * 400)
        .unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT));
    assert!(
        error
            .message()
            .contains("Pushy notification schedule time cannot exceed 1 year.")
    );
}

/// `InvalidArgumentException` with the message of the one-year limit.
fn assert_exceeds_one_year(error: &symfony_notifier::Error) {
    assert!(error.is_a(INVALID_ARGUMENT));
    assert!(
        error
            .message()
            .contains("Pushy notification schedule time cannot exceed 1 year.")
    );
}

#[test]
fn testScheduleBoundFollowsTheGlobalClock() {
    let _guard = ClockSensitiveTrait::before_test();
    let one_year_later = ClockSensitiveTrait::mock_time("2020-01-01 00:00:00")
        .unwrap()
        .now()
        .modify("+1 year")
        .unwrap()
        .get_timestamp();

    let options = PushyOptions::default()
        .schedule(one_year_later - 1)
        .unwrap();
    assert_eq!(
        Some(&Value::Int(one_year_later - 1)),
        options.to_array().get(&"schedule".into())
    );

    let error = PushyOptions::default()
        .schedule(one_year_later)
        .unwrap_err();
    assert_exceeds_one_year(&error);
}

#[test]
fn testScheduleBoundFollowsTheGivenClock() {
    let clock = MockClock::new("2020-01-01 00:00:00", None).unwrap();
    let one_year_later = clock.now().modify("+1 year").unwrap().get_timestamp();

    let error = PushyOptions::default()
        .with_clock(Arc::new(clock))
        .schedule(one_year_later)
        .unwrap_err();
    assert_exceeds_one_year(&error);
}

#[test]
fn testCollapseKeyTooLong() {
    let error = PushyOptions::default()
        .collapse_key(&"a".repeat(33))
        .unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT));
    assert!(
        error
            .message()
            .contains("Pushy notification collapse key cannot be longer than 32 characters.")
    );
}

#[test]
fn testRecipientIdWithMultipleDevices() {
    let options = PushyOptions::default().to(Value::Array(PhpArray::list([
        Value::from("first"),
        Value::from("second"),
    ])));

    assert_eq!(None, options.recipient_id());
}
