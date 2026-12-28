//! Upstream: symfony/bandwidth-notifier Tests/BandwidthOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_bandwidth_notifier::BandwidthOptions;
use symfony_notifier::message::MessageOptionsInterface;

#[test]
fn testBandwidthOptions() {
    let bandwidth_options = BandwidthOptions::default()
        .media(PhpArray::list(vec![Value::from("foo")]))
        .tag("test_tag")
        .account_id("test_account_id")
        .application_id("test_application_id")
        .expiration("test_expiration")
        .priority("test_priority");

    let expected = PhpArray::from_iter([
        (
            "media",
            Value::Array(PhpArray::list(vec![Value::from("foo")])),
        ),
        ("tag", Value::from("test_tag")),
        ("accountId", Value::from("test_account_id")),
        ("applicationId", Value::from("test_application_id")),
        ("expiration", Value::from("test_expiration")),
        ("priority", Value::from("test_priority")),
    ]);
    assert!(Value::Array(expected).identical(&Value::Array(bandwidth_options.to_array())));
}
