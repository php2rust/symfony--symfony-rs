//! Upstream: symfony/firebase-notifier Tests/Notification/IOSNotificationTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_firebase_notifier::notification::IOSNotification;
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
            "apns",
            Value::Array(PhpArray::from_iter([(
                "payload",
                Value::Array(PhpArray::from_iter([(
                    "aps",
                    Value::Array(PhpArray::from_iter([
                        ("sound", Value::from("default")),
                        ("badge", Value::from("5")),
                        ("category", Value::from("OPEN_ACTIVITY")),
                        (
                            "alert",
                            Value::Array(PhpArray::from_iter([
                                ("subtitle", Value::from("Test Subtitle")),
                                ("body_loc_key", Value::from("body_key")),
                                (
                                    "body_loc_args",
                                    Value::Array(PhpArray::list([
                                        Value::from("arg1"),
                                        Value::from("arg2"),
                                    ])),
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
                    ])),
                )])),
            )])),
        ),
        ("topic", Value::from("device_token")),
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
            ("notification", Value::Array(PhpArray::new())),
            ("data", Value::Array(PhpArray::list([]))),
            (
                "apns",
                Value::Array(PhpArray::from_iter([(
                    "payload",
                    Value::Array(PhpArray::from_iter([(
                        "aps",
                        Value::Array(PhpArray::from_iter([
                            ("sound", Value::from("ping.aiff")),
                            ("badge", Value::from("10")),
                            (
                                "alert",
                                Value::Array(PhpArray::from_iter([(
                                    "subtitle",
                                    Value::from("Important"),
                                )])),
                            ),
                        ])),
                    )])),
                )])),
            ),
            ("topic", Value::from("device_token")),
        ]),
        result.to_array(),
    );
}
