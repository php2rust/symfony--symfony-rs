//! Upstream: symfony/all-my-sms-notifier Tests/AllMySmsOptionsTest.php

use php_value::{PhpArray, Value};
use symfony_all_my_sms_notifier::AllMySmsOptions;
use symfony_notifier::message::MessageOptionsInterface;

#[test]
fn testAllMySmsOptions() {
    let all_my_sms_options = AllMySmsOptions::default()
        .alerting(1)
        .date("test_date")
        .campaign_name("test_campaign_name")
        .cli_msg_id("test_cli_msg_id")
        .simulate(1)
        .unique_identifier("test_unique_identifier")
        .verbose(1);

    let mut expected = PhpArray::new();
    expected.insert("alerting", Value::from(1));
    expected.insert("date", Value::from("test_date"));
    expected.insert("campaignName", Value::from("test_campaign_name"));
    expected.insert("cliMsgId", Value::from("test_cli_msg_id"));
    expected.insert("simulate", Value::from(1));
    expected.insert("uniqueIdentifier", Value::from("test_unique_identifier"));
    expected.insert("verbose", Value::from(1));
    assert!(Value::Array(expected).identical(&Value::Array(all_my_sms_options.to_array())));
}
