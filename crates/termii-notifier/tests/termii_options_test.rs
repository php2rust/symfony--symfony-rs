//! Upstream: symfony/termii-notifier Tests/TermiiOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_termii_notifier::TermiiOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testTermiiOptions() {
    let termii_options = TermiiOptions::new(PhpArray::new())
        .r#type("test_type")
        .channel("test_channel")
        .media("test_media_url", "test_media_caption");

    assert_same_array(
        PhpArray::from_iter([
            ("type", Value::from("test_type")),
            ("channel", Value::from("test_channel")),
            (
                "media",
                Value::Array(PhpArray::from_iter([
                    ("url", Value::from("test_media_url")),
                    ("caption", Value::from("test_media_caption")),
                ])),
            ),
        ]),
        termii_options.to_array(),
    );
}
