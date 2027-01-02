//! Upstream: symfony/discord-notifier Tests/DiscordTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_discord_notifier::DiscordTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_http_client::{MockBody, MockHttpClient, MockResponse};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, assert_transport_exception, json_encode, mock_client, mock_response,
    recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> DiscordTransport {
    let transport = DiscordTransport::new(
        "testToken",
        "testWebhookId",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

#[rstest]
#[case::d0("discord://host.test?webhook_id=testWebhookId", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: DiscordTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: DiscordTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: DiscordTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: DiscordTransport,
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
fn testSendWithErrorResponseThrows() {
    let body = json_encode(&Value::Array(PhpArray::from_iter([
        ("message", Value::from("testDescription")),
        ("code", Value::from("testErrorCode")),
    ])));
    let transport = create_transport(Some(responses_client(vec![mock_response(&body, 400)])));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    let message = error.message();
    let description = message.find("testDescription").unwrap();
    assert!(message[description + "testDescription".len() + 1..].contains("testErrorCode"));
}

fn failure_client(case: &str) -> SharedHttpClient {
    let http_code = |code: i64| PhpArray::from_iter([("http_code", Value::from(code))]);
    match case {
        "unreachable_server" => std::sync::Arc::new(MockHttpClient::new(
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
        "html_error_page" => responses_client(vec![MockResponse::new(
            "<html>Bad Gateway</html>",
            http_code(502),
        )]),
        "empty_error_body" => responses_client(vec![MockResponse::new("", http_code(502))]),
        _ => responses_client(vec![MockResponse::new(
            MockBody::pieces([""]),
            http_code(502),
        )]),
    }
}

#[rstest]
#[case::unreachable_server("unreachable_server")]
#[case::html_error_page("html_error_page")]
#[case::empty_error_body("empty_error_body")]
#[case::error_body_read_failure("error_body_read_failure")]
fn testSendFailureDoesNotExposeCredentials(#[case] case: &str) {
    let transport = DiscordTransport::new(
        "secretToken",
        "testWebhookId",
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
fn testSendPreservesZeroContent() {
    let (client, requests) = recording_client(|_, _, _| mock_response("", 204));

    create_transport(Some(client)).send(&chat("0")).unwrap();

    assert_eq!(r#"{"content":"0"}"#, requests.body());
}

#[test]
fn testSendReportsNestedValidationErrors() {
    let client = responses_client(vec![mock_response(
        r#"{"message":"Invalid Form Body","errors":{"content":{"_errors":[{"message":"Content is too long."}]}}}"#,
        400,
    )]);

    assert_transport_exception(
        r#"(message: Invalid Form Body errors: {"content":{"_errors":[{"message":"Content is too long."}]}})"#,
        &create_transport(Some(client)),
        &chat("testMessage"),
    );
}
