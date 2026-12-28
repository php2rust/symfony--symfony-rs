//! Upstream: symfony/sweego-notifier Tests/SweegoOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_sweego_notifier::SweegoOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testSweegoOptions() {
    let sweego_options = SweegoOptions::default()
        .bat(true)
        .campaign_id("test_campaign_id")
        .shorten_urls(true)
        .shorten_with_protocol(false)
        .region("RE");

    assert_same_array(
        PhpArray::from_iter([
            ("bat", Value::Bool(true)),
            ("campaign_id", Value::from("test_campaign_id")),
            ("shorten_urls", Value::Bool(true)),
            ("shorten_with_protocol", Value::Bool(false)),
            ("region", Value::from("RE")),
        ]),
        sweego_options.to_array(),
    );
}
