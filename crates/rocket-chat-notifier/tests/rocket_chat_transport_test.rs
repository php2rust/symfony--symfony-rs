//! Upstream: symfony/rocket-chat-notifier Tests/RocketChatTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_rocket_chat_notifier::RocketChatTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_http_client::{MockBody, MockHttpClient, MockResponse};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, mock_client, mock_response, recording_client, responses_client, unbuffered_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(
    client: Option<SharedHttpClient>,
    channel: Option<&str>,
) -> RocketChatTransport {
    RocketChatTransport::new(
        "testAccessToken",
        channel,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("rocketchat://rocketchat.com", create_transport(None, None))]
#[case::d1(
    "rocketchat://rocketchat.com?channel=testChannel",
    create_transport(None, Some("testChannel"))
)]
fn testToString(#[case] expected: &str, #[case] transport: RocketChatTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None, None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: RocketChatTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None, None))]
#[case::d1(dummy(), create_transport(None, None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: RocketChatTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None, None))]
#[case::d1(dummy(), create_transport(None, None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: RocketChatTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&create_transport(None, None));
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None, None));
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&create_transport(None, None));
}

fn failure_client(case: &str) -> SharedHttpClient {
    let http_code = |code: i64| PhpArray::from_iter([("http_code", Value::from(code))]);
    match case {
        "unreachable_server" => Arc::new(MockHttpClient::new(
            ResponseFactory::callback(|_, url, _| {
                let error = format!(
                    "Could not resolve host for \"{}\".",
                    String::from_utf8_lossy(url)
                );
                Ok(Returned::Response(MockResponse::new(
                    "",
                    PhpArray::from_iter([("error", Value::from(error))]),
                )))
            }),
            None,
        )),
        "error_body_read_failure" => responses_client(vec![MockResponse::new(
            MockBody::pieces([""]),
            http_code(502),
        )]),
        "html_success_page" => {
            responses_client(vec![MockResponse::new("<html>OK</html>", http_code(200))])
        }
        "empty_success_body" => responses_client(vec![MockResponse::new("", http_code(200))]),
        _ => responses_client(vec![MockResponse::new(
            MockBody::pieces([""]),
            http_code(200),
        )]),
    }
}

#[rstest]
#[case::unreachable_server("unreachable_server")]
#[case::error_body_read_failure("error_body_read_failure")]
#[case::html_success_page("html_success_page")]
#[case::empty_success_body("empty_success_body")]
#[case::success_body_read_failure("success_body_read_failure")]
fn testSendFailureDoesNotExposeCredentials(#[case] case: &str) {
    let transport = RocketChatTransport::new(
        "secretToken",
        Some("testChannel"),
        Some(failure_client(case)),
        None,
    )
    .unwrap();

    let error = transport
        .send(&chat("testMessage"))
        .expect_err("The transport should have thrown.");
    assert!(
        error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"),
        "{}: {}",
        error.class_name(),
        error.message()
    );
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretToken"), "{e}");
        current = e.source();
    }
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r#"{"success":true}"#, 200));

    create_transport(Some(client), None)
        .send(&chat("0"))
        .unwrap();

    assert!(Value::from("0").identical(&requests.json("text")));
}

#[test]
fn testAcceptedRocketChatMessageWithoutResponseBuffering() {
    let client = unbuffered_client(mock_response(
        r#"{"success":true,"message":{"_id":"123"}}"#,
        200,
    ));

    let sent = create_transport(Some(client), None)
        .send(&chat("Hello"))
        .unwrap()
        .unwrap();

    assert_eq!(Some("123".to_owned()), sent.get_message_id());
}
