//! Upstream: symfony/microsoft-teams-notifier Tests/MicrosoftTeamsTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_microsoft_teams_notifier::{MicrosoftTeamsOptions, MicrosoftTeamsTransport};
use rstest::rstest;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_http_client::{MockBody, MockHttpClient, MockResponse};
use symfony_notifier::message::{ChatMessage, SharedMessage};
use symfony_notifier::notification::Notification;
use symfony_notifier::test::http::{
    Returned, assert_transport_exception, callback_client, mock_client, responses_client,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, text};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> MicrosoftTeamsTransport {
    let transport =
        MicrosoftTeamsTransport::new("/testPath", Some(client.unwrap_or_else(mock_client)), None)
            .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

#[rstest]
#[case::d0("microsoftteams://host.test/testPath", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: MicrosoftTeamsTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: MicrosoftTeamsTransport,
) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: MicrosoftTeamsTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: MicrosoftTeamsTransport,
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

/// `new MockResponse($body, ['response_headers' => [$name => [$value]],
/// 'http_code' => $code])`.
fn response_with_header(body: &str, header: Option<(&str, &str)>, http_code: i64) -> Returned {
    let mut info = PhpArray::from_iter([("http_code", Value::from(http_code))]);
    if let Some((name, value)) = header {
        info.insert(
            "response_headers",
            Value::Array(PhpArray::from_iter([(
                name,
                Value::Array(PhpArray::list([Value::from(value)])),
            )])),
        );
    }
    Returned::Response(MockResponse::new(body, info))
}

/// The client of the `assertJsonStringEqualsJsonString($expectedBody,
/// $options['body'])` tests.
fn expect_body(expected_body: &'static str) -> SharedHttpClient {
    callback_client(move |_, _, options| {
        let expected = php2rs_compatibility_tools::value::json::decode_assoc(
            expected_body.as_bytes(),
            512,
            false,
        )
        .unwrap();
        let actual = php2rs_compatibility_tools::value::json::decode_assoc(
            text(at(options, "body")).as_bytes(),
            512,
            false,
        )
        .unwrap();
        assert!(
            php2rs_compatibility_tools::value::ops::compare(&expected, &actual)
                == std::cmp::Ordering::Equal,
            "{expected:?} != {actual:?}"
        );

        response_with_header("1", Some(("request-id", "testRequestId")), 200)
    })
}

/// The `TransportException` a send of `testMessage` throws.
fn send_error(client: SharedHttpClient) -> symfony_notifier::Error {
    let error = create_transport(Some(client))
        .send(&chat("testMessage"))
        .unwrap_err();
    assert!(
        error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"),
        "{error:?}"
    );
    error
}

#[test]
fn testSendWithErrorResponseThrows() {
    let client = callback_client(|_, _, _| {
        response_with_header(
            "testErrorMessage",
            Some(("request-id", "testRequestId")),
            400,
        )
    });

    assert!(send_error(client).message().contains("testErrorMessage"));
}

#[test]
fn testSendWithErrorRequestIdThrows() {
    let client = responses_client(vec![MockResponse::new("", PhpArray::new())]);

    assert!(
        send_error(client)
            .message()
            .contains("request-id not found")
    );
}

#[test]
fn testSendWithErrorResponseWithoutRequestIdThrowsActualError() {
    let client = responses_client(vec![MockResponse::new(
        "actualErrorBody",
        PhpArray::from_iter([("http_code", Value::from(400))]),
    )]);

    assert!(send_error(client).message().contains("actualErrorBody"));
}

#[test]
fn testSendViaWorkflowAcceptsAcceptedStatusAndServiceRequestIdHeader() {
    let client = callback_client(|_, _, _| {
        response_with_header(
            "",
            Some(("x-ms-service-request-id", "testServiceRequestId")),
            202,
        )
    });

    let transport = create_transport(Some(client));

    let sent_message = transport.send(&chat("testMessage")).unwrap().unwrap();

    assert_eq!(
        Some("testServiceRequestId".to_owned()),
        sent_message.get_message_id()
    );
}

#[test]
fn testSend() {
    let client = expect_body(
        r#"{"@context":"https://schema.org/extensions","@type":"MessageCard","text":"testMessage"}"#,
    );

    let transport = create_transport(Some(client));

    transport.send(&chat("testMessage")).unwrap();
}

#[test]
fn testSendWithOptionsAndTextOverwritesChatMessage() {
    let options = MicrosoftTeamsOptions::new(PhpArray::from_iter([(
        "text",
        Value::from("optionsTestMessage"),
    )]))
    .unwrap();

    let client = expect_body(
        r#"{"@context":"https://schema.org/extensions","@type":"MessageCard","text":"optionsTestMessage"}"#,
    );

    let transport = create_transport(Some(client));

    transport
        .send(&chat_with("testMessage", Arc::new(options)))
        .unwrap();
}

#[test]
fn testSendWithOptionsAsMessageCard() {
    let options =
        MicrosoftTeamsOptions::new(PhpArray::from_iter([("title", Value::from("title"))])).unwrap();

    let client = expect_body(
        r#"{"@context":"https://schema.org/extensions","@type":"MessageCard","text":"testMessage","title":"title"}"#,
    );

    let transport = create_transport(Some(client));

    transport
        .send(&chat_with("testMessage", Arc::new(options)))
        .unwrap();
}

#[test]
fn testSendFromNotification() {
    let notification = Arc::new(Notification::new("testMessage", &[]));
    let chat_message: SharedMessage = Arc::new(ChatMessage::from_notification(&notification));

    let client = expect_body(
        r#"{"@context":"https://schema.org/extensions","@type":"MessageCard","text":"testMessage"}"#,
    );

    let transport = create_transport(Some(client));

    transport.send(&chat_message).unwrap();
}

/// `sendFailureProvider()`.
fn failure_client(case: &str) -> SharedHttpClient {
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
        _ => responses_client(vec![MockResponse::new(
            MockBody::pieces([""]),
            PhpArray::from_iter([
                ("http_code", Value::from(502)),
                (
                    "response_headers",
                    Value::Array(PhpArray::from_iter([(
                        "request-id",
                        Value::Array(PhpArray::list([Value::from("testRequestId")])),
                    )])),
                ),
            ]),
        )]),
    }
}

#[rstest]
#[case::unreachable_server("unreachable_server")]
#[case::error_body_read_failure("error_body_read_failure")]
fn testSendFailureDoesNotExposeCredentials(#[case] case: &str) {
    let transport =
        MicrosoftTeamsTransport::new("/webhookb2/secretPath", Some(failure_client(case)), None)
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
        assert!(!e.to_string().contains("secretPath"), "{e}");
        current = e.source();
    }
}

#[test]
fn testThrottledWebhookWithRequestIdThrows() {
    let client = responses_client(vec![MockResponse::new(
        "Microsoft Teams endpoint returned HTTP error 429",
        PhpArray::from_iter([(
            "response_headers",
            Value::Array(PhpArray::from_iter([(
                "request-id",
                Value::Array(PhpArray::list([Value::from("testRequestId")])),
            )])),
        )]),
    )]);

    assert_transport_exception(
        "Microsoft Teams endpoint returned HTTP error 429",
        &create_transport(Some(client)),
        &chat("testMessage"),
    );
}
