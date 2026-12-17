//! Upstream: symfony/firebase-notifier Tests/Notification/IOSNotificationTest.php

use php_value::{PhpArray, Value};
use symfony_firebase_notifier::notification::IOSNotification;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testIOSNotificationOptions() {
    let notification = IOSNotification::new(
        "device_token",
        PhpArray::from_iter([
            ("title", Value::from("Test Title")),
            ("body", Value::from("Test Body")),
        ]),
        PhpArray::from_iter([("key", Value::from("value"))]),
    );

    assert_same_array(
        PhpArray::from_iter([
            ("to", Value::from("device_token")),
            (
                "notification",
                Value::Array(PhpArray::from_iter([
                    ("title", Value::from("Test Title")),
                    ("body", Value::from("Test Body")),
                ])),
            ),
            (
                "data",
                Value::Array(PhpArray::from_iter([("key", Value::from("value"))])),
            ),
        ]),
        notification.to_array(),
    );

    assert_eq!(Some("device_token".to_owned()), notification.recipient_id());
}

#[test]
fn testIOSNotificationWithAllOptions() {
    let notification = IOSNotification::new("device_token", PhpArray::new(), PhpArray::new())
        .title("New Title")
        .body("New Body")
        .data(PhpArray::from_iter([("custom", Value::from("data"))]))
        .sound("default")
        .badge("5")
        .click_action("OPEN_ACTIVITY")
        .subtitle("Test Subtitle")
        .body_loc_key("body_key")
        .body_loc_args(PhpArray::list([Value::from("arg1"), Value::from("arg2")]))
        .title_loc_key("title_key")
        .title_loc_args(PhpArray::list([
            Value::from("title_arg1"),
            Value::from("title_arg2"),
        ]));

    let expected = PhpArray::from_iter([
        ("to", Value::from("device_token")),
        (
            "notification",
            Value::Array(PhpArray::from_iter([
                ("title", Value::from("New Title")),
                ("body", Value::from("New Body")),
                ("sound", Value::from("default")),
                ("badge", Value::from("5")),
                ("click_action", Value::from("OPEN_ACTIVITY")),
                ("subtitle", Value::from("Test Subtitle")),
                ("body_loc_key", Value::from("body_key")),
                (
                    "body_loc_args",
                    Value::Array(PhpArray::list([Value::from("arg1"), Value::from("arg2")])),
                ),
                ("title_loc_key", Value::from("title_key")),
                (
                    "title_loc_args",
                    Value::Array(PhpArray::list([
                        Value::from("title_arg1"),
                        Value::from("title_arg2"),
                    ])),
                ),
            ])),
        ),
        (
            "data",
            Value::Array(PhpArray::from_iter([("custom", Value::from("data"))])),
        ),
    ]);

    assert_same_array(expected, notification.to_array());
}

#[test]
fn testIOSNotificationChaining() {
    let notification = IOSNotification::new("device_token", PhpArray::new(), PhpArray::new());

    let result = notification
        .sound("ping.aiff")
        .badge("10")
        .subtitle("Important");

    assert_same_array(
        PhpArray::from_iter([
            ("to", Value::from("device_token")),
            (
                "notification",
                Value::Array(PhpArray::from_iter([
                    ("sound", Value::from("ping.aiff")),
                    ("badge", Value::from("10")),
                    ("subtitle", Value::from("Important")),
                ])),
            ),
            ("data", Value::Array(PhpArray::list([]))),
        ]),
        result.to_array(),
    );
}
