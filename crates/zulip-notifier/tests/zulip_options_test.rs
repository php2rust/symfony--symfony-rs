//! Upstream: symfony/zulip-notifier Tests/ZulipOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_zulip_notifier::ZulipOptions;
use symfony_notifier::message::MessageOptionsInterface;

/// `['topic' => $topic, 'recipient' => $recipient]`.
fn expected(topic: Option<&str>, recipient: Option<&str>) -> Value {
    let value = |v: Option<&str>| v.map_or(Value::Null, Value::from);
    Value::Array(PhpArray::from_iter([
        ("topic", value(topic)),
        ("recipient", value(recipient)),
    ]))
}

#[test]
fn testZulipOptions() {
    let options = ZulipOptions::new(Some("Test Topic"), Some("user@example.com"));

    assert!(
        expected(Some("Test Topic"), Some("user@example.com"))
            .identical(&Value::Array(options.to_array()))
    );

    assert_eq!(Some("user@example.com".to_owned()), options.recipient_id());
}

#[test]
fn testZulipOptionsWithNullValues() {
    let options = ZulipOptions::new(None, None);

    assert!(expected(None, None).identical(&Value::Array(options.to_array())));

    assert_eq!(None, options.recipient_id());
}

#[test]
fn testZulipOptionsWithTopicMethod() {
    let mut options = ZulipOptions::new(None, None);
    options.topic("New Topic");

    assert!(expected(Some("New Topic"), None).identical(&Value::Array(options.to_array())));

    assert_eq!(None, options.recipient_id());
}

#[test]
fn testZulipOptionsChaining() {
    let mut options = ZulipOptions::new(None, None);
    let options_ptr = std::ptr::from_ref(&options);

    let result = options.topic("Discussion");

    assert!(std::ptr::eq(options_ptr, result));
    assert!(expected(Some("Discussion"), None).identical(&Value::Array(options.to_array())));
}

#[test]
fn testZulipOptionsWithStream() {
    let options = ZulipOptions::new(Some("Deploy Notifications"), Some("engineering"));

    assert!(
        expected(Some("Deploy Notifications"), Some("engineering"))
            .identical(&Value::Array(options.to_array()))
    );

    assert_eq!(Some("engineering".to_owned()), options.recipient_id());
}

#[test]
fn testZulipOptionsModification() {
    let mut options = ZulipOptions::new(Some("Initial Topic"), Some("initial@example.com"));

    options.topic("Updated Topic");

    assert!(
        expected(Some("Updated Topic"), Some("initial@example.com"))
            .identical(&Value::Array(options.to_array()))
    );

    assert_eq!(
        Some("initial@example.com".to_owned()),
        options.recipient_id()
    );
}
