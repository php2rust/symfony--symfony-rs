//! Upstream: symfony/firebase-notifier Tests/Notification/AndroidNotificationTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_firebase_notifier::notification::AndroidNotification;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testAndroidNotificationOptions() {
    let notification = AndroidNotification::new(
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
fn testAndroidNotificationWithAllOptions() {
    let notification = AndroidNotification::new("device_token", PhpArray::new(), PhpArray::new())
        .title("New Title")
        .body("New Body")
        .data(PhpArray::from_iter([("custom", Value::from("data"))]))
        .channel_id("channel_123")
        .icon("notification_icon")
        .sound("notification_sound")
        .tag("tag_123")
        .color("#FF0000")
        .click_action("OPEN_ACTIVITY")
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
            "android",
            Value::Array(PhpArray::from_iter([(
                "notification",
                Value::Array(PhpArray::from_iter([
                    ("channel_id", Value::from("channel_123")),
                    ("icon", Value::from("notification_icon")),
                    ("sound", Value::from("notification_sound")),
                    ("tag", Value::from("tag_123")),
                    ("color", Value::from("#FF0000")),
                    ("click_action", Value::from("OPEN_ACTIVITY")),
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
            )])),
        ),
        ("topic", Value::from("device_token")),
    ]);

    assert_same_array(expected, notification.to_array());
}

#[test]
fn testAndroidNotificationChaining() {
    let notification = AndroidNotification::new("device_token", PhpArray::new(), PhpArray::new());

    let result = notification.channel_id("test_channel").icon("test_icon");

    assert_same_array(
        PhpArray::from_iter([
            ("notification", Value::Array(PhpArray::new())),
            ("data", Value::Array(PhpArray::list([]))),
            (
                "android",
                Value::Array(PhpArray::from_iter([(
                    "notification",
                    Value::Array(PhpArray::from_iter([
                        ("channel_id", Value::from("test_channel")),
                        ("icon", Value::from("test_icon")),
                    ])),
                )])),
            ),
            ("topic", Value::from("device_token")),
        ]),
        result.to_array(),
    );
}
