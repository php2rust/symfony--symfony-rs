//! Upstream: symfony/novu-notifier Tests/NovuOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_novu_notifier::NovuOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

fn overrides() -> PhpArray {
    PhpArray::from_iter([(
        "email",
        Value::Array(PhpArray::from_iter([
            ("from", Value::from("no-reply@example.com")),
            ("senderName", Value::from("No-Reply")),
        ])),
    )])
}

fn context() -> PhpArray {
    PhpArray::from_iter([
        ("tenant", Value::from("tenant-id")),
        ("app", Value::from("app-id")),
    ])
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
    )
    .with_context(context());

    assert_same_array(
        PhpArray::from_iter([
            ("firstName", Value::from("Joe")),
            ("lastName", Value::from("Smith")),
            ("email", Value::from("test@example.com")),
            ("phone", Value::Null),
            ("avatar", Value::Null),
            ("locale", Value::Null),
            ("overrides", Value::Array(overrides())),
            ("context", Value::Array(context())),
        ]),
        options.to_array(),
    );
}
