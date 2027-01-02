//! Upstream: symfony/simple-textin-notifier Tests/SimpleTextinTransportTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_simple_textin_notifier::SimpleTextinTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, mock_client, mock_response, recording_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> SimpleTextinTransport {
    create_transport_from(client, "test_from")
}

fn create_transport_from(client: Option<SharedHttpClient>, from: &str) -> SimpleTextinTransport {
    SimpleTextinTransport::new(
        "test_api_key",
        Some(from),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0(
    "simpletextin://api-app2.simpletexting.com?from=test_from",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: SimpleTextinTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SimpleTextinTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: SimpleTextinTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SimpleTextinTransport,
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

#[rstest]
#[case::no_zero_at_start_if_phone_number("+0")]
#[case::phone_number_too_short("+1")]
fn testInvalidArgumentExceptionIsThrownIfFromIsInvalid(#[case] from: &str) {
    let transport = create_transport_from(None, from);

    let error = transport.send(&sms("+33612345678", "Hello!")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert!(error.message().contains(&format!(
        "The \"From\" number \"{from}\" is not a valid phone number."
    )));
}

#[rstest]
#[case::d0("+11")]
#[case::d1("+112")]
#[case::d2("+1123")]
#[case::d3("+11234")]
#[case::d4("+112345")]
#[case::d5("+1123456")]
#[case::d6("+11234567")]
#[case::d7("+112345678")]
#[case::d8("+1123456789")]
#[case::d9("+11234567891")]
#[case::d10("+112345678912")]
#[case::d11("+1123456789123")]
#[case::d12("+11234567891234")]
#[case::d13("+112345678912345")]
fn testNoInvalidArgumentExceptionIsThrownIfFromIsValid(#[case] from: &str) {
    let message = sms("+33612345678", "Hello!");
    let client = callback_client(|method, url, _options| {
        assert_eq!("POST", method);
        assert_eq!("https://api-app2.simpletexting.com/v2/api/messages", url);

        Returned::Response(mock_response(r#"{"id":"foo"}"#, 201))
    });
    let transport = create_transport_from(Some(client), from);
    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("foo".to_owned()), sent_message.get_message_id());
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r#"{"id":"1"}"#, 201));

    create_transport_from(Some(client), "+33612345679")
        .send(&sms("+33612345678", "0"))
        .unwrap();

    assert!(Value::from("0").identical(&requests.json("text")));
}
