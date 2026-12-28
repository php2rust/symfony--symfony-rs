//! Upstream: symfony/firebase-notifier Tests/FirebaseTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_firebase_notifier::{FirebaseOptions, FirebaseTransport};
use rstest::rstest;
use symfony_http_client::{MockResponse, Response};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, header_lines, json_body, json_encode, mock_client, responses_client,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, get, text};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

/// `PRIVATE_KEY`: upstream's test key.
const PRIVATE_KEY: &str = include_str!("fixtures/private-key.pem");

fn create_transport(client: Option<SharedHttpClient>) -> FirebaseTransport {
    FirebaseTransport::new(
        "test_project_id",
        "firebase-adminsdk-test@test-project.iam.gserviceaccount.com",
        "private_key_id",
        PRIVATE_KEY,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("firebase://fcm.googleapis.com", create_transport(None))]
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

/// `new MockResponse(json_encode(['error' => ['message' => 'testErrorCode']]),
/// ['response_headers' => ['content-type' => ['application/json']],
/// 'http_code' => $httpCode])`.
fn error_response(http_code: i64) -> Response {
    let error = Value::Array(PhpArray::from_iter([(
        "message",
        Value::from("testErrorCode"),
    )]));
    let body = json_encode(&Value::Array(PhpArray::from_iter([("error", error)])));

    json_mock_response(&body, http_code)
}

/// `new MockResponse($body, ['response_headers' => ['content-type' =>
/// ['application/json']], 'http_code' => $httpCode])`.
fn json_mock_response(body: &str, http_code: i64) -> Response {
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

/// A client that gives the sent `message` to `check`.
fn message_client(check: impl Fn(&PhpArray) + Send + Sync + 'static) -> SharedHttpClient {
    callback_client(move |_method, _url, options| {
        let Value::Array(body) = json_body(options) else {
            panic!("no JSON object");
        };
        let Value::Array(message) = at(&body, "message") else {
            panic!("no message");
        };
        check(message);

        Returned::Response(json_mock_response(
            r#"{"name":"projects/test_project_id/messages/1"}"#,
            200,
        ))
    })
}

fn recipient_options() -> FirebaseOptions {
    FirebaseOptions::new("recipient-id", PhpArray::new(), PhpArray::new())
}

#[rstest]
#[case::subject("Hello!", recipient_options())]
#[case::body_option("body option", recipient_options().body("body option"))]
fn testSendSetsTheNotificationBody(
    #[case] expected_body: &'static str,
    #[case] options: FirebaseOptions,
) {
    let client = message_client(move |message| {
        assert_eq!(
            &Value::from(expected_body),
            get(at(message, "notification"), "body")
        );
    });

    create_transport(Some(client))
        .send(&chat_with("Hello!", options_of(options)))
        .unwrap();
}

#[test]
fn testSendOmitsEmptyData() {
    let client = message_client(|message| assert!(!message.contains_key(&"data".into())));

    create_transport(Some(client))
        .send(&chat_with("Hello!", options_of(recipient_options())))
        .unwrap();
}

#[rstest]
#[case::string_keys(PhpArray::from_iter([("key", Value::from("value"))]), r#""data":{"key":"value"}"#)]
#[case::integer_like_keys(
    PhpArray::list([Value::from("zero"), Value::from("one")]),
    r#""data":{"0":"zero","1":"one"}"#
)]
fn testSendKeepsData(#[case] data: PhpArray, #[case] expected: &'static str) {
    let client = callback_client(move |_method, _url, options| {
        let body = text(at(options, "body"));
        assert!(body.contains(expected), "{body}");

        Returned::Response(json_mock_response(
            r#"{"name":"projects/test_project_id/messages/1"}"#,
            200,
        ))
    });

    create_transport(Some(client))
        .send(&chat_with(
            "Hello!",
            options_of(FirebaseOptions::new("recipient-id", PhpArray::new(), data)),
        ))
        .unwrap();
}

/// The signature of the JWT (deterministic: RSASSA-PKCS1-v1_5) and its use
/// for a second message. The token was made with PHP's
/// `openssl_sign($header.'.'.$payload, $signature, $key,
/// \OPENSSL_ALGO_SHA256)`.
#[test]
fn the_jwt_is_the_one_of_php_and_is_used_again() {
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
    let client = callback_client(|_method, url, options| {
        assert_eq!(
            "https://fcm.googleapis.com/v1/projects/test_project_id/messages:send",
            url
        );
        assert!(
            header_lines(options)
                .iter()
                .any(|header| header == include_str!("fixtures/authorization.txt").trim_end()),
            "{:?}",
            header_lines(options)
        );

        Returned::Response(json_mock_response(
            r#"{"name":"projects/test_project_id/messages/1"}"#,
            200,
        ))
    });
    let transport = create_transport(Some(client));

    for time in [1_700_000_000, 1_700_003_539] {
        let _clock = php2rs_compatibility_tools::value::clock::mock(time);
        let sent_message = transport
            .send(&chat_with("Hello!", options_of(recipient_options())))
            .unwrap()
            .unwrap();
        assert_eq!(
            Some("projects/test_project_id/messages/1".to_owned()),
            sent_message.get_message_id()
        );
    }
}
