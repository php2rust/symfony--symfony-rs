//! Upstream: symfony/termii-notifier Tests/TermiiTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_termii_notifier::{TermiiOptions, TermiiTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, json_response, mock_client, mock_response, recording_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

/// `createTransport($client, $from = 'from')`.
fn create_transport_from(client: Option<SharedHttpClient>, from: &str) -> TermiiTransport {
    TermiiTransport::new(
        "apiKey",
        from,
        "generic",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn create_transport(client: Option<SharedHttpClient>) -> TermiiTransport {
    create_transport_from(client, "from")
}

/// The reply `{"message": "Successfully sent", "message_id": "foo", ...}`.
fn created() -> Returned {
    Returned::Response(json_response(
        &Value::Array(PhpArray::from_iter([
            ("message", Value::from("Successfully sent")),
            ("message_id", Value::from("foo")),
            ("balance", Value::Int(9)),
            ("user", Value::from("Foo Bar")),
        ])),
        200,
    ))
}

#[rstest]
#[case::too_short("aa")]
#[case::too_long("abcdefghijkl")]
#[case::no_zero_at_start_if_phone_number("+0")]
#[case::phone_number_too_short("+1")]
fn testInvalidArgumentExceptionIsThrownIfFromIsInvalid(#[case] from: &str) {
    let transport = create_transport_from(None, from);

    let error = transport.send(&sms("+33612345678", "Hello!")).unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(
        format!(
            "The \"From\" number \"{from}\" is not a valid phone number, shortcode, or alphanumeric sender ID."
        ),
        error.to_string()
    );
}

#[rstest]
#[case::d0("abc")]
#[case::d1("abcd")]
#[case::d2("abcde")]
#[case::d3("abcdef")]
#[case::d4("abcdefg")]
#[case::d5("abcdefgh")]
#[case::d6("abcdefghi")]
#[case::d7("abcdefghij")]
#[case::d8("abcdefghijk")]
#[case::d9("abcdef ghij")]
#[case::d10(" abcdefghij")]
#[case::d11("abcdefghij ")]
#[case::d12("+11")]
#[case::d13("+112")]
#[case::d14("+1123")]
#[case::d15("+11234")]
#[case::d16("+112345")]
#[case::d17("+1123456")]
#[case::d18("+11234567")]
#[case::d19("+112345678")]
#[case::d20("+1123456789")]
#[case::d21("+11234567891")]
#[case::d22("+112345678912")]
#[case::d23("+1123456789123")]
#[case::d24("+11234567891234")]
#[case::d25("+112345678912345")]
fn testNoInvalidArgumentExceptionIsThrownIfFromIsValid(#[case] from: &str) {
    let message = sms("+33612345678", "Hello!");

    let client = callback_client(|method, url, _options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.ng.termii.com/api/sms/send", url);

        created()
    });

    let transport = create_transport_from(Some(client), from);

    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("foo".to_owned()), sent_message.get_message_id());
}

#[rstest]
#[case::d0(
    "termii://api.ng.termii.com?from=from&channel=generic",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: TermiiTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(
    sms_with(
        "0611223344",
        "Hello!",
        "from",
        Some(options(TermiiOptions::new(PhpArray::from_iter([(
            "from",
            Value::from("foo"),
        )])))),
    ),
    create_transport(None)
)]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: TermiiTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: TermiiTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: TermiiTransport,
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
fn testSendMessageEqualToZero() {
    let (client, requests) =
        recording_client(|_, _, _| mock_response(r#"{"message_id":"1"}"#, 200));

    create_transport(Some(client))
        .send(&sms("+33612345678", "0"))
        .unwrap();

    assert!(Value::from("0").identical(&requests.json("sms")));
}
