//! Upstream: symfony/message-bird-notifier Tests/MessageBirdOptionsTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_message_bird_notifier::MessageBirdOptions;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

#[test]
fn testMessageBirdOptions() {
    let message_bird_options = MessageBirdOptions::default()
        .r#type("test_type")
        .scheduled_datetime("test_scheduled_datetime")
        .created_datetime("test_created_datetime")
        .data_coding("test_data_coding")
        .gateway(999)
        .group_ids(PhpArray::list([Value::from("test_group_ids")]))
        .m_class(888)
        .reference("test_reference")
        .report_url("test_report_url")
        .shorten_urls(true)
        .type_details("test_type_details")
        .validity(777);

    assert_same_array(
        PhpArray::from_iter([
            ("type", Value::from("test_type")),
            ("scheduledDatetime", Value::from("test_scheduled_datetime")),
            ("createdDatetime", Value::from("test_created_datetime")),
            ("dataCoding", Value::from("test_data_coding")),
            ("gateway", Value::Int(999)),
            (
                "groupIds",
                Value::Array(PhpArray::list([Value::from("test_group_ids")])),
            ),
            ("mClass", Value::Int(888)),
            ("reference", Value::from("test_reference")),
            ("reportUrl", Value::from("test_report_url")),
            ("shortenUrls", Value::Bool(true)),
            ("typeDetails", Value::from("test_type_details")),
            ("validity", Value::Int(777)),
        ]),
        message_bird_options.to_array(),
    );
}
