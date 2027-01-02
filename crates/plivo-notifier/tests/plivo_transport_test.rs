//! Upstream: symfony/plivo-notifier Tests/PlivoTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_plivo_notifier::{PlivoOptions, PlivoTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, json_encode, mock_client, mock_response, recording_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>, from: &str) -> PlivoTransport {
    PlivoTransport::new(
        "authId",
        "authToken",
        from,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("plivo://api.plivo.com?from=from", create_transport(None, "from"))]
fn testToString(#[case] expected: &str, #[case] transport: PlivoTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None, "from"))]
#[case::d1(sms_with("0611223344", "Hello!", "from", Some(options(PlivoOptions::new(PhpArray::from_iter([("src", Value::from("foo"))]))))), create_transport(None, "from"))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: PlivoTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None, "from"))]
#[case::d1(dummy(), create_transport(None, "from"))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: PlivoTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None, "from"))]
#[case::d1(dummy(), create_transport(None, "from"))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: PlivoTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(None, "from"));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None, "from"));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(None, "from"));
}

#[rstest]
#[case::too_short("a")]
#[case::too_long("abcdefghijkl")]
#[case::no_zero_at_start_if_phone_number("+0")]
#[case::phone_number_too_short("+1")]
fn testInvalidArgumentExceptionIsThrownIfFromIsInvalid(#[case] from: &str) {
    let transport = create_transport(None, from);

    let error = transport.send(&sms("+33612345678", "Hello!")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert!(error.message().contains(&format!(
        "The \"From\" number \"{from}\" is not a valid phone number, shortcode, or alphanumeric sender ID."
    )));
}

#[rstest]
#[case::d0("ab")]
#[case::d1("abc")]
#[case::d2("abcd")]
#[case::d3("abcde")]
#[case::d4("abcdef")]
#[case::d5("abcdefg")]
#[case::d6("abcdefgh")]
#[case::d7("abcdefghi")]
#[case::d8("abcdefghij")]
#[case::d9("abcdefghijk")]
#[case::d10("abcdef ghij")]
#[case::d11(" abcdefghij")]
#[case::d12("abcdefghij ")]
#[case::d13("+11")]
#[case::d14("+112")]
#[case::d15("+1123")]
#[case::d16("+11234")]
#[case::d17("+112345")]
#[case::d18("+1123456")]
#[case::d19("+11234567")]
#[case::d20("+112345678")]
#[case::d21("+1123456789")]
#[case::d22("+11234567891")]
#[case::d23("+112345678912")]
#[case::d24("+1123456789123")]
#[case::d25("+11234567891234")]
#[case::d26("+112345678912345")]
fn testNoInvalidArgumentExceptionIsThrownIfFromIsValid(#[case] from: &str) {
    let message = sms("+33612345678", "Hello!");
    let client = callback_client(|method, url, _options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.plivo.com/v1/Account/authId/Message/", url);

        Returned::Response(mock_response(
            &json_encode(&Value::Array(PhpArray::from_iter([
                ("message", Value::from("message(s) queued")),
                (
                    "message_uuid",
                    Value::Array(PhpArray::list([Value::from("foo")])),
                ),
                ("api_id", Value::from("bar")),
            ]))),
            202,
        ))
    });
    let transport = create_transport(Some(client), from);
    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("foo".to_owned()), sent_message.get_message_id());
}

#[test]
fn testSendKeepsFalseOptionValues() {
    let (client, requests) =
        recording_client(|_, _, _| mock_response(r#"{"message_uuid":{"uuid":["uuid"]}}"#, 202));

    create_transport(Some(client), "from")
        .send(&sms_with(
            "+33611223344",
            "Hello!",
            "from",
            Some(options(PlivoOptions::default().log(false))),
        ))
        .unwrap();

    assert!(Value::Bool(false).identical(&requests.json("log")));
}
