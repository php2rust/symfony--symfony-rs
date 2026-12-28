//! Upstream: symfony/facebook-page-notifier Tests/FacebookPageTransportTest.php

use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_facebook_page_notifier::{FacebookPageOptions, FacebookPageTransport};
use rstest::rstest;
use symfony_notifier::Error;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, at, callback_client, header_lines, json_response, mock_client, mock_response,
    responses_client, text,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> FacebookPageTransport {
    FacebookPageTransport::new(
        "page-access-token",
        "1895547427139786",
        "v26.0",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[test]
fn testToString() {
    test_case::to_string(
        "facebook-page://graph.facebook.com?page_id=1895547427139786&api_version=v26.0",
        &create_transport(None),
    );
}

#[rstest]
#[case::d0(chat("Hello!"))]
#[case::d1(chat_with("Hello!", options(FacebookPageOptions::default().link("https://example.com"))))]
fn testSupportedMessages(#[case] message: SharedMessage) {
    test_case::supported_messages(&message, &create_transport(None));
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessages(#[case] message: SharedMessage) {
    test_case::unsupported_messages(&message, &create_transport(None));
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
) {
    test_case::unsupported_messages_throw(&message, &create_transport(None));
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

/// The exception of `send($message)`.
fn send_error(transport: &FacebookPageTransport, message: &SharedMessage) -> Error {
    transport.send(message).unwrap_err()
}

fn assert_exception(class: &str, message: &str, error: &Error) {
    assert!(
        error.is_a(&format!("Symfony\\Component\\Notifier\\Exception\\{class}")),
        "{}",
        error.class_name()
    );
    assert!(error.message().contains(message), "{}", error.message());
}

/// `parse_str($options['body'], $body)`.
fn form_body(options: &PhpArray) -> PhpArray {
    parse_str(text(at(options, "body")).as_bytes())
}

fn assert_authorized(options: &PhpArray) {
    assert!(header_lines(options).contains(&"Authorization: Bearer page-access-token".to_owned()));
}

fn json_id(id: &str) -> Returned {
    Returned::Response(json_response(
        &Value::Array(PhpArray::from_iter([("id", Value::from(id))])),
        200,
    ))
}

/// `$body[$key] ?? null`.
fn string(body: &PhpArray, key: &str) -> Option<String> {
    let value = at(body, key);
    (!value.is_null()).then(|| text(value))
}

#[test]
fn testSendPostsMessageAndAccessTokenToPageFeed() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://graph.facebook.com/v26.0/1895547427139786/feed",
            url
        );
        let body = form_body(options);
        assert_eq!(Some("Hello from Navi"), string(&body, "message").as_deref());
        assert_authorized(options);
        assert_eq!(None, string(&body, "access_token"));

        json_id("1895547427139786_42")
    });

    let sent_message = create_transport(Some(client))
        .send(&chat("Hello from Navi"))
        .unwrap()
        .unwrap();

    assert_eq!(
        Some("1895547427139786_42"),
        sent_message.get_message_id().as_deref()
    );
}

#[test]
fn testSendIncludesOptionalLink() {
    let client = callback_client(|_, _, options| {
        let body = form_body(options);
        assert_eq!(
            Some("https://example.com/article"),
            string(&body, "link").as_deref()
        );
        assert_authorized(options);
        assert_eq!(None, string(&body, "access_token"));

        json_id("page_1")
    });
    let message = chat_with(
        "Read this",
        options(FacebookPageOptions::default().link("https://example.com/article")),
    );

    let sent_message = create_transport(Some(client))
        .send(&message)
        .unwrap()
        .unwrap();

    assert_eq!(Some("page_1"), sent_message.get_message_id().as_deref());
}

#[test]
fn testSendThrowsOnNonSuccessfulResponse() {
    let client = responses_client(vec![mock_response(
        r#"{"error":{"message":"Invalid OAuth access token."}}"#,
        400,
    )]);

    assert_exception(
        "TransportException",
        "Invalid OAuth access token.",
        &send_error(&create_transport(Some(client)), &chat("Hello")),
    );
}

#[test]
fn testSendThrowsTransportExceptionOnNonJsonErrorResponse() {
    let client = responses_client(vec![mock_response(
        "<html><body>502 Bad Gateway</body></html>",
        502,
    )]);

    assert_exception(
        "TransportException",
        "502 Bad Gateway",
        &send_error(&create_transport(Some(client)), &chat("Hello")),
    );
}

#[test]
fn testSendThrowsTransportExceptionOnNonJsonSuccessfulResponse() {
    let client = responses_client(vec![mock_response("", 200)]);

    assert_exception(
        "TransportException",
        "malformed response from the Facebook Graph API",
        &send_error(&create_transport(Some(client)), &chat("Hello")),
    );
}
