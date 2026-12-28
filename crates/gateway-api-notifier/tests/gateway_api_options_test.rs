//! Upstream: symfony/gateway-api-notifier Tests/GatewayApiOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_gateway_api_notifier::GatewayApiOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testGatewayApiOptions() {
    let gateway_api_options = GatewayApiOptions::default()
        .class("test_class")
        .callback_url("test_callback_url")
        .user_ref("test_user_ref")
        .label("test_label");

    assert_same_array(
        PhpArray::from_iter([
            ("class", Value::from("test_class")),
            ("callback_url", Value::from("test_callback_url")),
            ("userref", Value::from("test_user_ref")),
            ("label", Value::from("test_label")),
        ]),
        gateway_api_options.to_array(),
    );
}
