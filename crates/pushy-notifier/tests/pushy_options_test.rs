//! Upstream: symfony/pushy-notifier Tests/PushyOptionsTest.php

use php_value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;
use symfony_pushy_notifier::{InterruptionLevel, PushyOptions};

const INVALID_ARGUMENT: &str = "Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException";

#[test]
fn testPushyOptions() {
    let schedule = php_value::clock::time() + 3600;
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
    let error = PushyOptions::default()
        .schedule(php_value::clock::time() + 86_400 * 400)
        .unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT));
    assert!(
        error
            .message()
            .contains("Pushy notification schedule time cannot exceed 1 year.")
    );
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
