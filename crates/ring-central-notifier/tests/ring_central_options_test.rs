//! Upstream: symfony/ring-central-notifier Tests/RingCentralOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_ring_central_notifier::RingCentralOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testRingCentralOptions() {
    let ring_central_options = RingCentralOptions::default().country(
        "test_country_id",
        Some("test_country_iso_code"),
        Some("test_country_name"),
        Some("test_country_uri"),
        Some("test_country_calling_code"),
    );

    assert_same_array(
        PhpArray::from_iter([(
            "country",
            Value::Array(PhpArray::from_iter([
                ("id", Value::from("test_country_id")),
                ("isoCode", Value::from("test_country_iso_code")),
                ("name", Value::from("test_country_name")),
                ("uri", Value::from("test_country_uri")),
                ("callingCode", Value::from("test_country_calling_code")),
            ])),
        )]),
        ring_central_options.to_array(),
    );
}
