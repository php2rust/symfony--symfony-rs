//! Upstream: symfony/twilio-notifier Tests/TwilioTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_twilio_notifier::TwilioTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{Returned, callback_client, json_response, mock_client};
use symfony_notifier::test::messages::{chat, dummy, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

/// `createTransport($client, $from = 'from')`.
fn create_transport_from(client: Option<SharedHttpClient>, from: &str) -> TwilioTransport {
    TwilioTransport::new(
        "accountSid",
        "authToken",
        from,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn create_transport(client: Option<SharedHttpClient>) -> TwilioTransport {
    create_transport_from(client, "from")
}

/// The `201` reply `{"sid": "123", "message": "foo", "more_info": "bar"}`.
fn created() -> Returned {
    Returned::Response(json_response(
        &Value::Array(PhpArray::from_iter([
            ("sid", Value::from("123")),
            ("message", Value::from("foo")),
            ("more_info", Value::from("bar")),
        ])),
        201,
    ))
}

#[rstest]
#[case::too_short("a")]
#[case::too_long("abcdefghijkl")]
#[case::no_zero_at_start_if_phone_number("+0")]
#[case::phone_number_to_short("+1")]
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
#[case::too_short("a")]
#[case::too_long("abcdefghijkl")]
#[case::no_zero_at_start_if_phone_number("+0")]
#[case::phone_number_to_short("+1")]
fn testInvalidArgumentExceptionIsThrownIfSmsMessageFromIsInvalid(#[case] from: &str) {
    let transport = create_transport(None);

    let error = transport
        .send(&sms_with("+33612345678", "Hello!", from, None))
        .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(
        format!(
            "The \"From\" number \"{from}\" is not a valid phone number, shortcode, or alphanumeric sender ID."
        ),
        error.to_string()
    );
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
#[case::d27("whatsapp:+11")]
#[case::d28("whatsapp:+112")]
#[case::d29("whatsapp:+1123")]
#[case::d30("whatsapp:+11234")]
#[case::d31("whatsapp:+112345")]
#[case::d32("whatsapp:+1123456")]
#[case::d33("whatsapp:+11234567")]
#[case::d34("whatsapp:+112345678")]
#[case::d35("whatsapp:+1123456789")]
#[case::d36("whatsapp:+11234567891")]
#[case::d37("whatsapp:+112345678912")]
#[case::d38("whatsapp:+1123456789123")]
#[case::d39("whatsapp:+11234567891234")]
#[case::d40("whatsapp:+112345678912345")]
fn testNoInvalidArgumentExceptionIsThrownIfFromIsValid(#[case] from: &str) {
    let message = sms("+33612345678", "Hello!");

    let client = callback_client(|method, url, _options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://api.twilio.com/2010-04-01/Accounts/accountSid/Messages.json",
            url
        );

        created()
    });

    let transport = create_transport_from(Some(client), from);

    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("123".to_owned()), sent_message.get_message_id());
}

#[rstest]
#[case::d0("twilio://api.twilio.com?from=from", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: TwilioTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: TwilioTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: TwilioTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: TwilioTransport,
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
