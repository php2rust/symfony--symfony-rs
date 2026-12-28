//! Upstream: symfony/one-signal-notifier Tests/OneSignalOptionsTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_one_signal_notifier::OneSignalOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

fn en_fr(en: &str, fr: &str) -> PhpArray {
    PhpArray::from_iter([("en", Value::from(en)), ("fr", Value::from(fr))])
}

/// `new \DateTimeImmutable('Thu Sep 24 2015 14:00:00 GMT-0700 (PDT)')`:
/// the compat date parser does not read that text, so the same instant
/// (PHP gives `2015-09-24 14:00:00 -07:00`) is written as ISO 8601.
fn send_after() -> DateTimeImmutable {
    DateTimeImmutable::new("2015-09-24T14:00:00-07:00", None).unwrap()
}

#[test]
fn testOneSignalOptions() {
    let one_signal_options = OneSignalOptions::default()
        .headings(en_fr("English Heading", "French Heading"))
        .contents(en_fr("English Content", "French Content"))
        .url("https://example.com")
        .data(PhpArray::from_iter([("foo", Value::from("bar"))]))
        .send_after(&send_after())
        .external_id("d637f30d-f709-4bed-9e2c-63637cb91894")
        .is_external_user_id(true);

    assert_same_array(
        PhpArray::from_iter([
            (
                "headings",
                Value::Array(en_fr("English Heading", "French Heading")),
            ),
            (
                "contents",
                Value::Array(en_fr("English Content", "French Content")),
            ),
            ("url", Value::from("https://example.com")),
            (
                "data",
                Value::Array(PhpArray::from_iter([("foo", Value::from("bar"))])),
            ),
            ("send_after", Value::from("2015-09-24 14:00:00-0700")),
            (
                "external_id",
                Value::from("d637f30d-f709-4bed-9e2c-63637cb91894"),
            ),
            ("is_external_user_id", Value::Bool(true)),
        ]),
        one_signal_options.to_array(),
    );
}
