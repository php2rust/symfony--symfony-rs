//! Upstream: symfony/isendpro-notifier Tests/IsendproTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_isendpro_notifier::IsendproTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{json_encode, mock_client, mock_response, responses_client};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> IsendproTransport {
    let transport = IsendproTransport::new(
        "accound_key_id",
        None,
        false,
        false,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

#[rstest]
#[case::d0("isendpro://host.test?no_stop=0&sandbox=0", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: IsendproTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: IsendproTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: IsendproTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: IsendproTransport,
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

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\TransportException";

/// `json_encode(['etat' => ['etat' => [$details]]])`.
fn etat(details: PhpArray) -> String {
    let etat = PhpArray::from_iter([(
        "etat",
        Value::Array(PhpArray::list([Value::Array(details)])),
    )]);
    json_encode(&Value::Array(PhpArray::from_iter([(
        "etat",
        Value::Array(etat),
    )])))
}

#[test]
fn testSendWithErrorResponseThrowsTransportException() {
    let client = responses_client(vec![mock_response("", 500)]);

    let transport = create_transport(Some(client));

    let error = transport.send(&sms("phone", "testMessage")).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(
        error
            .message()
            .contains("Unable to send the SMS: error 500.")
    );
}

#[test]
fn testSendWithErrorResponseContainingDetailsThrowsTransportException() {
    let body = etat(PhpArray::from_iter([
        ("code", Value::from("3")),
        ("message", Value::from("Your credentials are incorrect")),
    ]));
    let client = responses_client(vec![mock_response(&body, 400)]);

    let transport = create_transport(Some(client));

    let error = transport.send(&sms("phone", "testMessage")).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(error.message().contains(
        "Unable to send the SMS: error 400. Details from iSendPro: 3: \"Your credentials are incorrect\"."
    ));
}

#[test]
fn testSendWithSuccessfulResponseDispatchesMessageEvent() {
    let body = etat(PhpArray::from_iter([("code", Value::from(0))]));
    let client = responses_client(vec![mock_response(&body, 200)]);

    let transport = create_transport(Some(client));

    let sent_message = transport
        .send(&sms("phone", "testMessage"))
        .unwrap()
        .unwrap();

    assert!(sent_message.get_message_id().is_some());
}
