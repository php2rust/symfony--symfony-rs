//! Upstream: symfony/unifonic-notifier Tests/UnifonicTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_unifonic_notifier::UnifonicTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{json_response, mock_client, responses_client};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

/// `createTransport($client, $host)`.
fn create_transport_on(client: Option<SharedHttpClient>, host: Option<&str>) -> UnifonicTransport {
    let transport = UnifonicTransport::new(
        "S3cr3t",
        Some("Sender"),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(host);
    transport
}

fn create_transport(client: Option<SharedHttpClient>) -> UnifonicTransport {
    create_transport_on(client, None)
}

#[rstest]
#[case::d0("unifonic://el.cloud.unifonic.com?from=Sender", create_transport(None))]
#[case::d1(
    "unifonic://api.unifonic.com?from=Sender",
    create_transport_on(None, Some("api.unifonic.com"))
)]
fn testToString(#[case] expected: &str, #[case] transport: UnifonicTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: UnifonicTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: UnifonicTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: UnifonicTransport,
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

/// The error of a send to a client that replies `$body` with `$httpCode`.
fn error_of(body: &Value, http_code: i64) -> symfony_notifier::Error {
    let client = responses_client(vec![json_response(body, http_code)]);

    let transport = create_transport(Some(client));

    let error = transport.send(&sms("0611223344", "Hello!")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    error
}

#[test]
fn testSendFailedByStatusCode() {
    let error = error_of(&Value::Array(PhpArray::new()), 400);

    assert!(
        error.message().contains("Unable to send SMS"),
        "{}",
        error.message()
    );
}

#[test]
fn testSendFailed() {
    let error = error_of(
        &Value::Array(PhpArray::from_iter([
            ("success", Value::Bool(false)),
            ("errorCode", Value::from("ER-123")),
            ("message", Value::from("Lorem Ipsum")),
        ])),
        200,
    );

    assert_eq!(
        "Unable to send the SMS. Reason: \"Lorem Ipsum\". Error code: \"ER-123\".",
        error.message()
    );
}

#[test]
fn testSendSuccess() {
    let client = responses_client(vec![json_response(
        &Value::Array(PhpArray::from_iter([("success", Value::Bool(true))])),
        200,
    )]);

    let transport = create_transport_on(Some(client), Some("localhost"));
    let sent_message = transport
        .send(&sms("0611223344", "Hello!"))
        .unwrap()
        .unwrap();

    assert_eq!(
        "unifonic://localhost?from=Sender",
        sent_message.get_transport()
    );
    assert_eq!("Hello!", sent_message.get_original_message().subject());
}
