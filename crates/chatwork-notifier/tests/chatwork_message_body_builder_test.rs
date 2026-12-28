//! Upstream: symfony/chatwork-notifier Tests/ChatworkMessageBodyBuilderTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_chatwork_notifier::ChatworkMessageBodyBuilder;

fn list(items: &[&str]) -> Value {
    Value::Array(PhpArray::list(items.iter().map(|i| Value::from(*i))))
}

#[test]
fn testSetTo() {
    let builder = ChatworkMessageBodyBuilder::default().to(list(&["abc", "def"]));
    assert!(list(&["abc", "def"]).identical(&Value::Array(builder.to_property().clone())));

    let builder = builder.to(Value::from("ghi"));
    assert!(list(&["ghi"]).identical(&Value::Array(builder.to_property().clone())));
}

#[test]
fn testSetSelfUnread() {
    let builder = ChatworkMessageBodyBuilder::default().self_unread(true);
    assert!(builder.self_unread_property());
}

#[test]
fn testSetBody() {
    let builder = ChatworkMessageBodyBuilder::default().body("test body");
    assert_eq!("test body", builder.body_property());
}

#[test]
fn testGetMessageBody() {
    let builder = ChatworkMessageBodyBuilder::default()
        .to(list(&["abc", "def"]))
        .self_unread(true)
        .body("test body");

    let expected = PhpArray::from_iter([
        ("body", Value::from("[To:abc]\n[To:def]\ntest body")),
        ("self_unread", Value::from(true)),
    ]);
    assert!(Value::Array(expected).identical(&Value::Array(builder.get_message_body())));
}
