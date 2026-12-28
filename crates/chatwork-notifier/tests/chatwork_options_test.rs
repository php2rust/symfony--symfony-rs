//! Upstream: symfony/chatwork-notifier Tests/ChatworkOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_chatwork_notifier::ChatworkOptions;
use symfony_notifier::message::MessageOptionsInterface;

#[test]
fn testSetTo() {
    let ids = Value::Array(PhpArray::list(vec![Value::from("abc"), Value::from("def")]));
    let options = ChatworkOptions::default().to(ids.clone());
    let expected = PhpArray::from_iter([("to", ids)]);
    assert!(Value::Array(expected).identical(&Value::Array(options.to_array())));

    let options = options.to(Value::from("ghi"));
    let expected = PhpArray::from_iter([("to", Value::from("ghi"))]);
    assert!(Value::Array(expected).identical(&Value::Array(options.to_array())));
}

#[test]
fn testSetSelfUnread() {
    let options = ChatworkOptions::default().self_unread(true);
    let expected = PhpArray::from_iter([("selfUnread", Value::from(true))]);
    assert!(Value::Array(expected).identical(&Value::Array(options.to_array())));
}
