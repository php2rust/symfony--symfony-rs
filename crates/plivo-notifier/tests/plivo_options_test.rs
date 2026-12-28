//! Upstream: symfony/plivo-notifier Tests/PlivoOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_plivo_notifier::PlivoOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testPlivoOptions() {
    let plivo_options = PlivoOptions::default()
        .log(true)
        .method("test_method")
        .url("test_url")
        .media_urls("test_media_urls")
        .powerpack_uuid("test_powerpack_uuid")
        .trackable(true)
        .r#type("test_type");

    assert_same_array(
        PhpArray::from_iter([
            ("log", Value::Bool(true)),
            ("method", Value::from("test_method")),
            ("url", Value::from("test_url")),
            ("media_urls", Value::from("test_media_urls")),
            ("powerpack_uuid", Value::from("test_powerpack_uuid")),
            ("trackable", Value::Bool(true)),
            ("type", Value::from("test_type")),
        ]),
        plivo_options.to_array(),
    );
}
