//! Upstream: symfony/click-send-notifier Tests/ClickSendOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_click_send_notifier::ClickSendOptions;
use symfony_notifier::message::MessageOptionsInterface;

#[test]
fn testClickSendOptions() {
    let click_send_options = ClickSendOptions::default()
        .country("test_country")
        .custom_string("test_custom_string")
        .from_email("test_from_email")
        .list_id("test_list_id")
        .schedule(999)
        .source("test_source");

    let expected = PhpArray::from_iter([
        ("country", Value::from("test_country")),
        ("custom_string", Value::from("test_custom_string")),
        ("from_email", Value::from("test_from_email")),
        ("list_id", Value::from("test_list_id")),
        ("schedule", Value::from(999)),
        ("source", Value::from("test_source")),
    ]);
    assert!(Value::Array(expected).identical(&Value::Array(click_send_options.to_array())));
}
