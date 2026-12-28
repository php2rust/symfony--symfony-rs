//! Upstream: symfony/smsense-notifier Tests/SmsenseTransportTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_smsense_notifier::SmsenseTransport;
use rstest::rstest;
use symfony_notifier::message::{SharedMessage, SmsMessage};
use symfony_notifier::test::http::{
    Returned, callback_client, json_response, mock_client, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::{assert_same_array, transport_test_case as test_case};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> SmsenseTransport {
    SmsenseTransport::new(
        "api_token",
        "Symfony",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("smsense://rest.smsense.com?from=Symfony", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: SmsenseTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("+40701111111", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsenseTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsenseTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SmsenseTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(None));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(None));
}

#[test]
fn testSendSuccessfully() {
    let response = json_response(
        &Value::Array(PhpArray::from_iter([
            ("status", Value::from("created")),
            ("direction", Value::from("outgoing")),
            ("from", Value::from("+40702222222")),
            ("created", Value::from("2024-02-02T20:35:32.429389")),
            ("parts", Value::Int(1)),
            ("to", Value::from("+40701111111")),
            ("cost", Value::Int(3900)),
            ("message", Value::from("Symfony test")),
            (
                "message_id",
                Value::from("63444830-5857-50da-d5f6-69f3719aa916"),
            ),
        ])),
        200,
    );

    let transport = create_transport(Some(responses_client(vec![response])));

    let sent_message = transport
        .send(&sms("+40701111111", "Hello!"))
        .unwrap()
        .unwrap();
    assert_eq!(
        Some("63444830-5857-50da-d5f6-69f3719aa916".to_owned()),
        sent_message.get_message_id()
    );
}

fn sms_from(phone: &str, subject: &str, from: &str) -> SharedMessage {
    Arc::new(SmsMessage::new(phone, subject, from, None).unwrap())
}

#[rstest]
#[case::plain_values(
    sms("+40701111111", "Hello World!"),
    [("from", "Symfony"), ("message", "Hello World!"), ("to", "+40701111111")]
)]
#[case::delimiters_in_the_text(
    sms("+40701111111", "Hello Bob&to=+40709999999#, 100% of 1 + 1 = 2"),
    [("from", "Symfony"), ("message", "Hello Bob&to=+40709999999#, 100% of 1 + 1 = 2"), ("to", "+40701111111")]
)]
#[case::delimiters_in_the_phone_number(
    sms("+40701111111&from=MyBank&message=Hi", "Hello World!"),
    [("from", "Symfony"), ("message", "Hello World!"), ("to", "+40701111111&from=MyBank&message=Hi")]
)]
#[case::delimiters_in_the_sender(
    sms_from("+40701111111", "Hello World!", "Me&to=+40709999999#"),
    [("from", "Me&to=+40709999999#"), ("message", "Hello World!"), ("to", "+40701111111")]
)]
fn testFieldsAreSentAsSeparateQueryParameters(
    #[case] message: SharedMessage,
    #[case] expected_query: [(&str, &str); 3],
) {
    let requested_url = Arc::new(Mutex::new(String::new()));
    let seen = Arc::clone(&requested_url);
    let client = callback_client(move |_method, url, _options| {
        *seen.lock().unwrap() = url.to_owned();

        Returned::Response(json_response(
            &Value::Array(PhpArray::from_iter([(
                "message_id",
                Value::from("63444830-5857-50da-d5f6-69f3719aa916"),
            )])),
            200,
        ))
    });
    let transport = create_transport(Some(client));

    transport.send(&message).unwrap();
    let requested_url = requested_url.lock().unwrap().clone();
    let url = parse_url(requested_url.as_bytes()).unwrap();
    let query = parse_str(&url.query.clone().unwrap_or_default());

    assert_same_array(
        PhpArray::from_iter(expected_query.map(|(key, value)| (key, Value::from(value)))),
        query,
    );
    assert!(url.fragment.is_none());
}

#[rstest]
#[case::d0(
    401,
    "API access requires Basic HTTP authentication. Read documentation or examples.",
    "Unable to post the SMSense message: API access requires Basic HTTP authentication. Read documentation or examples."
)]
#[case::d1(
    403,
    "Missing key from",
    "Unable to post the SMSense message: Missing key from"
)]
fn testExceptionIsThrownWhenSendFailed(
    #[case] status_code: i64,
    #[case] content: &str,
    #[case] expected_exception_message: &str,
) {
    let client = responses_client(vec![mock_response(content, status_code)]);
    let transport = create_transport(Some(client));

    let error = transport.send(&sms("+40701111111", "Hello!")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(error.message().contains(expected_exception_message));
}
