//! Upstream: symfony/firebase-notifier Tests/FirebaseTransportTest.php

use php_value::{PhpArray, Value};
use rstest::rstest;
use symfony_firebase_notifier::{FirebaseOptions, FirebaseTransport};
use symfony_http_client::{MockResponse, Response};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{json_encode, mock_client, responses_client};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> FirebaseTransport {
    FirebaseTransport::new(
        "username:password",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("firebase://fcm.googleapis.com/fcm/send", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: FirebaseTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: FirebaseTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: FirebaseTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: FirebaseTransport,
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

/// `new MockResponse(json_encode(['results' => [['error' => 'testErrorCode']]]),
/// ['response_headers' => ['content-type' => ['application/json']],
/// 'http_code' => $httpCode])`.
fn error_response(http_code: i64) -> Response {
    let error = Value::Array(PhpArray::from_iter([(
        "error",
        Value::from("testErrorCode"),
    )]));
    let body = json_encode(&Value::Array(PhpArray::from_iter([(
        "results",
        Value::Array(PhpArray::list([error])),
    )])));
    let content_type = Value::Array(PhpArray::list([Value::from("application/json")]));
    let info = PhpArray::from_iter([
        (
            "response_headers",
            Value::Array(PhpArray::from_iter([("content-type", content_type)])),
        ),
        ("http_code", Value::from(http_code)),
    ]);
    MockResponse::new(body, info)
}

#[rstest]
#[case::d0(error_response(200))]
#[case::d1(error_response(400))]
fn testSendWithErrorThrowsTransportException(#[case] response: Response) {
    let client = responses_client(vec![response]);
    let options = FirebaseOptions::new("recipient-id", PhpArray::new(), PhpArray::new());

    let transport = create_transport(Some(client));

    let error = transport
        .send(&chat_with("Hello!", options_of(options)))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
}

fn options_of(firebase_options: FirebaseOptions) -> symfony_notifier::message::SharedOptions {
    options(firebase_options)
}
