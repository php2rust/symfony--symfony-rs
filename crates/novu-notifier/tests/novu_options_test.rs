//! Upstream: symfony/novu-notifier Tests/NovuOptionsTest.php

use php_value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;
use symfony_novu_notifier::NovuOptions;

fn overrides() -> PhpArray {
    PhpArray::from_iter([(
        "email",
        Value::Array(PhpArray::from_iter([
            ("from", Value::from("no-reply@example.com")),
            ("senderName", Value::from("No-Reply")),
        ])),
    )])
}

#[test]
fn testToArray() {
    let options = NovuOptions::new(
        Some("123"),
        Some("Joe"),
        Some("Smith"),
        Some("test@example.com"),
        None,
        None,
        None,
        overrides(),
        PhpArray::new(),
    );

    assert_same_array(
        PhpArray::from_iter([
            ("firstName", Value::from("Joe")),
            ("lastName", Value::from("Smith")),
            ("email", Value::from("test@example.com")),
            ("phone", Value::Null),
            ("avatar", Value::Null),
            ("locale", Value::Null),
            ("overrides", Value::Array(overrides())),
        ]),
        options.to_array(),
    );
}
