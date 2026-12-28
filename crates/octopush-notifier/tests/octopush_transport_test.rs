//! Upstream: symfony/octopush-notifier Tests/OctopushTransportTest.php

use php2rs_rustfony_octopush_notifier::OctopushTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{mock_client, mock_response, responses_client};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> OctopushTransport {
    OctopushTransport::new(
        "userLogin",
        "apiKey",
        "from",
        "type",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0(
    "octopush://www.octopush-dm.com?from=from&type=type",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: OctopushTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("33611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: OctopushTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: OctopushTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: OctopushTransport,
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
fn testSend() {
    let client = responses_client(vec![mock_response(
        r#"{"error_code":"000","ticket":"api110000000021"}"#,
        200,
    )]);

    let sent_message = create_transport(Some(client))
        .send(&sms("33611223344", "Hello!"))
        .unwrap()
        .unwrap();

    assert_eq!(
        Some("api110000000021".to_owned()),
        sent_message.get_message_id()
    );
}

#[rstest]
#[case::d0(r#"{"error_code":"101"}"#, 200, "Unable to send the SMS: 101")]
#[case::d1("", 200, "Could not decode body to an array.")]
#[case::d2("<html>Bad Gateway</html>", 502, "Could not decode body to an array.")]
fn testSendWithErrorResponseThrowsTransportException(
    #[case] body: &str,
    #[case] status_code: i64,
    #[case] expected_message: &str,
) {
    let client = responses_client(vec![mock_response(body, status_code)]);

    let error = create_transport(Some(client))
        .send(&sms("33611223344", "Hello!"))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(error.message().contains(expected_message));
}
