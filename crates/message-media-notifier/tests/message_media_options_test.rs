//! Upstream: symfony/message-media-notifier Tests/MessageMediaOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_message_media_notifier::MessageMediaOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testMessageMediaOptions() {
    let message_media_options = MessageMediaOptions::default()
        .media(PhpArray::list([Value::from("test_media")]))
        .callback_url("test_callback_url")
        .format("test_format")
        .delivery_report(true)
        .expiry(999)
        .metadata(PhpArray::list([Value::from("test_metadata")]))
        .scheduled("test_scheduled")
        .subject("test_subject");

    assert_same_array(
        PhpArray::from_iter([
            (
                "media",
                Value::Array(PhpArray::list([Value::from("test_media")])),
            ),
            ("callback_url", Value::from("test_callback_url")),
            ("format", Value::from("test_format")),
            ("delivery_report", Value::from(true)),
            ("message_expiry_timestamp", Value::from(999)),
            (
                "metadata",
                Value::Array(PhpArray::list([Value::from("test_metadata")])),
            ),
            ("scheduled", Value::from("test_scheduled")),
            ("subject", Value::from("test_subject")),
        ]),
        message_media_options.to_array(),
    );
}
