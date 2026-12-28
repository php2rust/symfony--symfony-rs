//! Upstream: symfony/pager-duty-notifier Tests/PagerDutyOptionsTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_pager_duty_notifier::PagerDutyOptions;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_clock::{MockClock, SharedClock};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;
use symfony_notifier::transport::http_support::{at, get};

fn ping_time() -> Value {
    Value::Array(PhpArray::from_iter([("ping time", Value::from("1500ms"))]))
}

#[test]
fn testPayloadOptionsAreKept() {
    let options = PagerDutyOptions::new(
        "routing-key",
        "trigger",
        "error",
        PhpArray::from_iter([(
            "payload",
            Value::Array(PhpArray::from_iter([
                ("timestamp", Value::from("2015-07-17T08:42:58.315+00:00")),
                ("component", Value::from("postgres")),
                ("group", Value::from("prod-datapipe")),
                ("class", Value::from("deploy")),
                ("custom_details", ping_time()),
            ])),
        )]),
    )
    .unwrap();

    assert_same_array(
        PhpArray::from_iter([
            (
                "payload",
                Value::Array(PhpArray::from_iter([
                    ("severity", Value::from("error")),
                    ("timestamp", Value::from("2015-07-17T08:42:58.315+00:00")),
                    ("component", Value::from("postgres")),
                    ("group", Value::from("prod-datapipe")),
                    ("class", Value::from("deploy")),
                    ("custom_details", ping_time()),
                ])),
            ),
            ("routing_key", Value::from("routing-key")),
            ("event_action", Value::from("trigger")),
        ]),
        options.to_array(),
    );
}

#[test]
fn testTimestampIsNormalizedToRfc3339Extended() {
    let options = PagerDutyOptions::new(
        "routing-key",
        "trigger",
        "info",
        PhpArray::from_iter([(
            "payload",
            Value::Array(PhpArray::from_iter([(
                "timestamp",
                Value::from("2015-07-17T08:42:58.315UTC"),
            )])),
        )]),
    )
    .unwrap();

    assert_eq!(
        &Value::from("2015-07-17T08:42:58.315+00:00"),
        get(at(&options.to_array(), "payload"), "timestamp")
    );
}

#[test]
fn testAttachCustomDetails() {
    let options = PagerDutyOptions::new("routing-key", "trigger", "info", PhpArray::new())
        .unwrap()
        .attach_custom_details(&PhpArray::from_iter([("ping time", Value::from("1500ms"))]))
        .attach_custom_details(&PhpArray::from_iter([("load avg", Value::Float(0.75))]));

    let Value::Array(details) = get(at(&options.to_array(), "payload"), "custom_details").clone()
    else {
        panic!("custom_details is not an array");
    };
    assert_same_array(
        PhpArray::from_iter([
            ("ping time", Value::from("1500ms")),
            ("load avg", Value::Float(0.75)),
        ]),
        details,
    );
}

/// `new MockClock('2015-07-17 08:42:58.315', 'UTC')`.
fn mock_clock() -> MockClock {
    MockClock::new("2015-07-17 08:42:58.315", Some("UTC".into())).unwrap()
}

#[test]
fn testDefaultTimestampFollowsTheGlobalClock() {
    let _guard = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time(mock_clock().now().into_inner()).unwrap();

    let options = PagerDutyOptions::new("routing-key", "trigger", "info", PhpArray::new()).unwrap();

    assert_same_array(
        PhpArray::from_iter([
            ("routing_key", Value::from("routing-key")),
            ("event_action", Value::from("trigger")),
            (
                "payload",
                Value::Array(PhpArray::from_iter([
                    ("severity", Value::from("info")),
                    ("timestamp", Value::from("2015-07-17T08:42:58.315+00:00")),
                ])),
            ),
        ]),
        options.to_array(),
    );
}

#[test]
fn testDefaultTimestampFollowsTheGivenClock() {
    let clock: SharedClock = Arc::new(mock_clock());
    let options = PagerDutyOptions::with_clock(
        "routing-key",
        "trigger",
        "info",
        PhpArray::new(),
        Some(&clock),
    )
    .unwrap();

    assert_eq!(
        &Value::from("2015-07-17T08:42:58.315+00:00"),
        get(at(&options.to_array(), "payload"), "timestamp")
    );
}
