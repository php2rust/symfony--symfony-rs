//! Upstream: symfony/pushy-notifier Tests/PushyTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_pushy_notifier::{PushyOptions, PushyTransport};
use rstest::rstest;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_http_client::{MockBody, MockHttpClient, MockResponse};
use symfony_notifier::message::{PushMessage, SharedMessage};
use symfony_notifier::notification::Notification;
use symfony_notifier::test::http::{
    Returned, callback_client, json_encode, json_response, mock_client, mock_response,
    responses_client, unbuffered_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, push};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, text};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> PushyTransport {
    PushyTransport::new("apiKey", Some(client.unwrap_or_else(mock_client)), None).unwrap()
}

#[rstest]
#[case::d0("pushy://api.pushy.me", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: PushyTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(push("Hello!", "World", None), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: PushyTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: PushyTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: PushyTransport,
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

fn expected_body(message_subject: &str, message_content: &str) -> String {
    json_encode(&Value::Array(PhpArray::from_iter([
        ("to", Value::from("device")),
        ("time_to_live", Value::Int(0)),
        ("mutable_content", Value::Bool(false)),
        ("data", Value::from(message_content)),
        (
            "notification",
            Value::Array(PhpArray::from_iter([(
                "title",
                Value::from(message_subject),
            )])),
        ),
    ])))
}

/// A client that checks the JSON body and answers with a message id.
fn checking_client(expected_body: String) -> SharedHttpClient {
    callback_client(move |_method, _url, options| {
        assert_eq!(expected_body, text(at(options, "body")));

        Returned::Response(json_response(
            &Value::Array(PhpArray::from_iter([
                ("success", Value::Bool(true)),
                ("id", Value::from("123")),
            ])),
            200,
        ))
    })
}

#[test]
fn testSendWithOptions() {
    let message_subject = "testMessageSubject";
    let message_content = "testMessageContent";

    let transport = create_transport(Some(checking_client(expected_body(
        message_subject,
        message_content,
    ))));

    let options_ = PushyOptions::default()
        .to("device")
        .ttl(0)
        .unwrap()
        .mutable_content(false);

    let sent_message = transport
        .send(&push(
            message_subject,
            message_content,
            Some(options(options_)),
        ))
        .unwrap()
        .unwrap();

    assert_eq!(Some("123".to_owned()), sent_message.get_message_id());
}

#[test]
fn testSendWithNotification() {
    let message_subject = "testMessageSubject";
    let message_content = "testMessageContent";

    let options_ = PushyOptions::default()
        .to("device")
        .ttl(0)
        .unwrap()
        .mutable_content(false);

    let notification = Notification::new(message_subject, &[]);
    notification.content(message_content);
    let push_message = PushMessage::from_notification(&Arc::new(notification));
    push_message.set_options(options(options_));
    let push_message: SharedMessage = Arc::new(push_message);

    let transport = create_transport(Some(checking_client(expected_body(
        message_subject,
        message_content,
    ))));

    let sent_message = transport.send(&push_message).unwrap().unwrap();

    assert_eq!(Some("123".to_owned()), sent_message.get_message_id());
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
    let transport = PushyTransport::new("secretApiKey", Some(failure_client(case)), None).unwrap();

    let error = transport
        .send(&push(
            "testMessageSubject",
            "testMessageContent",
            Some(options(PushyOptions::default().to("device"))),
        ))
        .expect_err("The transport should have thrown.");
    assert!(
        error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"),
        "{}: {}",
        error.class_name(),
        error.message()
    );
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretApiKey"), "{e}");
        current = e.source();
    }
}

#[test]
fn testAcceptedPushyMessageWithoutResponseBuffering() {
    let client = unbuffered_client(mock_response(r#"{"id":"123","success":true}"#, 200));

    let sent = create_transport(Some(client))
        .send(&push(
            "Title",
            "Body",
            Some(options(PushyOptions::default().to("device"))),
        ))
        .unwrap()
        .unwrap();

    assert_eq!(Some("123".to_owned()), sent.get_message_id());
}
