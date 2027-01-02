//! Upstream: symfony/all-my-sms-notifier Tests/AllMySmsTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_all_my_sms_notifier::{AllMySmsOptions, AllMySmsTransport};
use rstest::rstest;
use symfony_notifier::message::{ChatMessage, SharedMessage, SmsMessage};
use symfony_notifier::test::http::{
    json_encode, mock_client, mock_response, recording_client, responses_client,
};
use symfony_notifier::test::{DummyMessage, transport_test_case as test_case};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>, from: Option<&str>) -> AllMySmsTransport {
    AllMySmsTransport::new(
        "login",
        "apiKey",
        from,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn sms(phone: &str, subject: &str) -> SharedMessage {
    Arc::new(SmsMessage::new(phone, subject, "", None).unwrap())
}

#[rstest]
#[case::d0("allmysms://api.allmysms.com", create_transport(None, None))]
#[case::d1(
    "allmysms://api.allmysms.com?from=TEST",
    create_transport(None, Some("TEST"))
)]
fn testToString(#[case] expected: &str, #[case] transport: AllMySmsTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"))]
#[case::d1(Arc::new(SmsMessage::new(
    "0611223344",
    "Hello!",
    "from",
    Some(Arc::new(AllMySmsOptions::new(
        php2rs_compatibility_tools::value::PhpArray::from_iter([("from", Value::from("foo"))])
    ))),
).unwrap()))]
fn testSupportedMessages(#[case] message: SharedMessage) {
    test_case::supported_messages(&message, &create_transport(None, None));
}

fn unsupported() -> [SharedMessage; 2] {
    [
        Arc::new(ChatMessage::new("Hello!", None)),
        DummyMessage::shared(),
    ]
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testUnsupportedMessages(#[case] index: usize) {
    test_case::unsupported_messages(&unsupported()[index], &create_transport(None, None));
}

#[rstest]
#[case::d0(0)]
#[case::d1(1)]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(#[case] index: usize) {
    test_case::unsupported_messages_throw(&unsupported()[index], &create_transport(None, None));
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(None, None));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None, None));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(None, None));
}

#[test]
fn testSentMessageInfo() {
    let sms_message = sms("0611223344", "lorem ipsum");

    let data = json_encode(&Value::Array(
        php2rs_compatibility_tools::value::PhpArray::from_iter([
            ("code", Value::from(100)),
            ("description", Value::from("Your messages have been sent")),
            ("smsId", Value::from("de4d766d-4faf-11e9-a8ef-0025907cf72e")),
            ("invalidNumbers", Value::from("")),
            ("nbContacts", Value::from(1)),
            ("nbSms", Value::from(1)),
            ("balance", Value::from(2.81)),
            ("cost", Value::from(0.19)),
        ]),
    ));

    let responses = vec![mock_response(&data, 201)];

    let transport = create_transport(Some(responses_client(responses)), None);
    let sent_message = transport.send(&sms_message).unwrap().unwrap();

    assert!(Value::from(1).identical(&sent_message.get_info_key("nbSms")));
    assert!(Value::from(2.81).identical(&sent_message.get_info_key("balance")));
    assert!(Value::from(0.19).identical(&sent_message.get_info_key("cost")));
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r#"{"smsId":"1"}"#, 201));

    create_transport(Some(client), None)
        .send(&sms("+33612345678", "0"))
        .unwrap();

    assert!(Value::from("0").identical(&requests.json("text")));
}
