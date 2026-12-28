//! Upstream: symfony/firebase-notifier Tests/Notification/WebNotificationTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_firebase_notifier::notification::WebNotification;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testWebNotificationOptions() {
    let notification = WebNotification::new(
        "device_token",
        PhpArray::from_iter([
            ("title", Value::from("Test Title")),
            ("body", Value::from("Test Body")),
        ]),
        PhpArray::from_iter([("key", Value::from("value"))]),
    );

    assert_same_array(
        PhpArray::from_iter([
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
            ("topic", Value::from("device_token")),
        ]),
        notification.to_array(),
    );

    assert_eq!(
        Some("[topic]device_token".to_owned()),
        notification.recipient_id()
    );
}

#[test]
fn testWebNotificationWithAllOptions() {
    let notification = WebNotification::new("device_token", PhpArray::new(), PhpArray::new())
        .title("New Title")
        .body("New Body")
        .data(PhpArray::from_iter([("custom", Value::from("data"))]))
        .icon("/images/icon.png")
        .click_action("https://example.com");

    let expected = PhpArray::from_iter([
        (
            "notification",
            Value::Array(PhpArray::from_iter([
                ("title", Value::from("New Title")),
                ("body", Value::from("New Body")),
            ])),
        ),
        (
            "data",
            Value::Array(PhpArray::from_iter([("custom", Value::from("data"))])),
        ),
        (
            "webpush",
            Value::Array(PhpArray::from_iter([(
                "notification",
                Value::Array(PhpArray::from_iter([
                    ("icon", Value::from("/images/icon.png")),
                    ("click_action", Value::from("https://example.com")),
                ])),
            )])),
        ),
        ("topic", Value::from("device_token")),
    ]);

    assert_same_array(expected, notification.to_array());
}

#[test]
fn testWebNotificationChaining() {
    let notification = WebNotification::new("device_token", PhpArray::new(), PhpArray::new());

    let result = notification
        .icon("/favicon.ico")
        .click_action("https://myapp.com/action");

    assert_same_array(
        PhpArray::from_iter([
            ("notification", Value::Array(PhpArray::new())),
            ("data", Value::Array(PhpArray::list([]))),
            (
                "webpush",
                Value::Array(PhpArray::from_iter([(
                    "notification",
                    Value::Array(PhpArray::from_iter([
                        ("icon", Value::from("/favicon.ico")),
                        ("click_action", Value::from("https://myapp.com/action")),
                    ])),
                )])),
            ),
            ("topic", Value::from("device_token")),
        ]),
        result.to_array(),
    );
}
