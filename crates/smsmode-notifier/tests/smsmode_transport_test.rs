//! Upstream: symfony/smsmode-notifier Tests/SmsmodeTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_smsmode_notifier::{SmsmodeOptions, SmsmodeTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{Returned, callback_client, json_response, mock_client};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, get, text};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

/// `createTransport($client, $from = 'test_from')`.
fn create_transport_from(client: Option<SharedHttpClient>, from: &str) -> SmsmodeTransport {
    SmsmodeTransport::new(
        "test_api_key",
        Some(from),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn create_transport(client: Option<SharedHttpClient>) -> SmsmodeTransport {
    create_transport_from(client, "test_from")
}

/// The `201` reply `{"messageId": "foo"}`.
fn created() -> Returned {
    Returned::Response(json_response(
        &Value::Array(PhpArray::from_iter([("messageId", Value::from("foo"))])),
        201,
    ))
}

#[rstest]
#[case::sender_number_too_send("aaaaaaaaaaaa")]
fn testInvalidArgumentExceptionIsThrownIfFromIsInvalid(#[case] from: &str) {
    let transport = create_transport_from(None, from);

    let error = transport.send(&sms("+33612345678", "Hello!")).unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(
        format!("The \"From\" value \"{from}\" is not a valid sender ID."),
        error.to_string()
    );
}

#[rstest]
#[case::d0("a")]
#[case::d1("ab")]
#[case::d2("abc")]
#[case::d3("abcd")]
#[case::d4("abcde")]
#[case::d5("abcdef")]
#[case::d6("abcdefg")]
#[case::d7("abcdefgh")]
#[case::d8("abcdefghi")]
#[case::d9("abcdefghij")]
#[case::d10("abcdefghijk")]
#[case::d11("abcdef ghij")]
#[case::d12(" abcdefghij")]
#[case::d13("abcdefghij ")]
fn testNoInvalidArgumentExceptionIsThrownIfFromIsValid(#[case] from: &str) {
    let message = sms("+33612345678", "Hello!");

    let client = callback_client(|method, url, _options| {
        assert_eq!("POST", method);
        assert_eq!("https://rest.smsmode.com/sms/v1/messages", url);

        created()
    });

    let transport = create_transport_from(Some(client), from);

    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("foo".to_owned()), sent_message.get_message_id());
}

#[test]
fn testHttpClientHasMandatoryHeaderAccept() {
    let message = sms("+33612345678", "Hello!");

    let transport = create_transport_from(
        Some(callback_client(|method, url, options| {
            assert_eq!("POST", method);
            assert_eq!("https://rest.smsmode.com/sms/v1/messages", url);
            assert_eq!(
                "Accept: application/json",
                text(get(get(at(options, "normalized_headers"), "accept"), 0))
            );

            created()
        })),
        "foo",
    );

    let result = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("foo".to_owned()), result.get_message_id());
}

#[rstest]
#[case::d0("smsmode://rest.smsmode.com?from=test_from", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: SmsmodeTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(
    sms_with(
        "0611223344",
        "Hello!",
        "from",
        Some(options(SmsmodeOptions::new(PhpArray::from_iter([(
            "ref_client",
            Value::from("test_ref_client"),
        )])))),
    ),
    create_transport(None)
)]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsmodeTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsmodeTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SmsmodeTransport,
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
