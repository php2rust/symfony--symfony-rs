//! Upstream: symfony/google-chat-notifier Tests/GoogleChatTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_google_chat_notifier::{GoogleChatOptions, GoogleChatTransport};
use rstest::rstest;
use symfony_http_client::{MockBody, MockResponse, Response};
use symfony_notifier::message::{ChatMessage, SharedMessage};
use symfony_notifier::notification::Notification;
use symfony_notifier::test::http::{
    Returned, callback_client, mock_client, mock_response, recording_client, responses_client, text,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::{TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport_with(
    client: Option<SharedHttpClient>,
    thread_key: Option<&str>,
) -> GoogleChatTransport {
    GoogleChatTransport::new(
        "My-Space",
        "theAccessKey",
        "theAccessToken=",
        thread_key,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn create_transport(client: Option<SharedHttpClient>) -> GoogleChatTransport {
    create_transport_with(client, None)
}

#[rstest]
#[case::d0("googlechat://chat.googleapis.com/My-Space", create_transport(None))]
#[case::d1(
    "googlechat://chat.googleapis.com/My-Space?thread_key=abcdefg",
    create_transport_with(None, Some("abcdefg"))
)]
fn testToString(#[case] expected: &str, #[case] transport: GoogleChatTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: GoogleChatTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: GoogleChatTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: GoogleChatTransport,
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

#[test]
fn testSendWithEmptyArrayResponseThrowsTransportException() {
    let client = responses_client(vec![mock_response("[]", 500)]);

    let transport = create_transport(Some(client));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(
        error
            .message()
            .contains("Unable to post the Google Chat message: \"[]\"")
    );
    assert_eq!(500, error.get_code());
}

#[test]
fn testSendWithErrorResponseThrowsTransportException() {
    let client = responses_client(vec![mock_response(
        r#"{"error":{"code":400,"message":"API key not valid. Please pass a valid API key.","status":"INVALID_ARGUMENT"}}"#,
        400,
    )]);

    let transport = create_transport(Some(client));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(
        error
            .message()
            .contains("API key not valid. Please pass a valid API key.")
    );
}

#[test]
fn testSendWithOptions() {
    let expected_body = r#"{"text":"testMessage","thread":{"threadKey":"My-Thread"}}"#;

    let client = callback_client(move |method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://chat.googleapis.com/v1/spaces/My-Space/messages?key=theAccessKey&token=theAccessToken%3D&messageReplyOption=REPLY_MESSAGE_FALLBACK_TO_NEW_THREAD",
            url
        );
        assert_eq!(expected_body, text(options.get(&"body".into()).unwrap()));

        Returned::Response(mock_response(
            r#"{"name":"spaces/My-Space/messages/abcdefg.hijklmno"}"#,
            200,
        ))
    });

    let transport = create_transport_with(Some(client), Some("My-Thread"));

    let sent_message = transport.send(&chat("testMessage")).unwrap().unwrap();

    assert_eq!(
        Some("spaces/My-Space/messages/abcdefg.hijklmno".to_owned()),
        sent_message.get_message_id()
    );
}

#[test]
fn testSendWithNotification() {
    let notification = Arc::new(Notification::new("testMessage", &[]));
    let chat_message: SharedMessage = Arc::new(ChatMessage::from_notification(&notification));

    let expected_body = r#"{"text":" *testMessage* "}"#;

    let client = callback_client(move |_method, _url, options| {
        assert_eq!(expected_body, text(options.get(&"body".into()).unwrap()));

        Returned::Response(mock_response(
            r#"{"name":"spaces/My-Space/messages/abcdefg.hijklmno","thread":{"name":"spaces/My-Space/threads/abcdefg.hijklmno"}}"#,
            200,
        ))
    });

    let transport = create_transport(Some(client));

    let sent_message = transport.send(&chat_message).unwrap().unwrap();

    assert_eq!(
        Some("spaces/My-Space/messages/abcdefg.hijklmno".to_owned()),
        sent_message.get_message_id()
    );
}

#[test]
fn testSendWithInvalidOptions() {
    // `$this->createStub(MessageOptionsInterface::class)`.
    let test_options = TestOptions::default();

    let client = responses_client(vec![mock_response("", 200)]);

    let transport = create_transport(Some(client));

    let error = transport
        .send(&chat_with("testMessage", options(test_options)))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\UnsupportedOptionsException"));
    assert!(error.message().contains(&format!(
        "The \"{}\" transport only supports instances of \"{}\" for options (instance of \"{}\" given).",
        GoogleChatTransport::CLASS,
        GoogleChatOptions::CLASS,
        TestOptions::CLASS
    )));
}

#[test]
fn testSendWith200ResponseButNotOk() {
    let expected_body = r#"{"text":"testMessage"}"#;

    let client = callback_client(move |_method, _url, options| {
        assert_eq!(expected_body, text(options.get(&"body".into()).unwrap()));

        Returned::Response(mock_response("testErrorCode", 200))
    });

    let transport = create_transport(Some(client));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
}

fn send_failure_client(case: &str) -> SharedHttpClient {
    let response = |body: MockBody, http_code: i64| -> Response {
        MockResponse::new(
            body,
            PhpArray::from_iter([("http_code", Value::from(http_code))]),
        )
    };
    match case {
        "unreachable_server" => callback_client(|_method, url, _options| {
            let error = format!("Could not resolve host for \"{url}\".");
            Returned::Response(MockResponse::new(
                "",
                PhpArray::from_iter([("error", Value::from(error))]),
            ))
        }),
        "html_error_page" => {
            responses_client(vec![response("<html>Bad Gateway</html>".into(), 502)])
        }
        "empty_error_body" => responses_client(vec![response("".into(), 502)]),
        _ => responses_client(vec![response(MockBody::pieces([""]), 502)]),
    }
}

#[rstest]
#[case::unreachable_server("unreachable_server")]
#[case::html_error_page("html_error_page")]
#[case::empty_error_body("empty_error_body")]
#[case::error_body_read_failure("error_body_read_failure")]
fn testSendFailureDoesNotExposeCredentials(#[case] case: &str) {
    let transport = GoogleChatTransport::new(
        "My-Space",
        "secretKey",
        "secretToken",
        None,
        Some(send_failure_client(case)),
        None,
    )
    .unwrap();

    let error = transport
        .send(&chat("testMessage"))
        .expect_err("The transport should have thrown.");
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretKey"), "{e}");
        assert!(!e.to_string().contains("secretToken"), "{e}");
        current = e.source();
    }
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) =
        recording_client(|_, _, _| mock_response(r#"{"name":"spaces/a/messages/1"}"#, 200));

    create_transport(Some(client)).send(&chat("0")).unwrap();

    assert!(Value::from("0").identical(&requests.json("text")));
}
