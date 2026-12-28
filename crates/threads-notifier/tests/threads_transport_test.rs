//! Upstream: symfony/threads-notifier Tests/ThreadsTransportTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_threads_notifier::{ThreadsOptions, ThreadsTransport};
use rstest::rstest;
use symfony_notifier::Error;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, at, callback_client, header_lines, json_response, mock_client, mock_response,
    responses_client, text,
};
use symfony_notifier::test::messages::{chat, chat_with, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> ThreadsTransport {
    ThreadsTransport::new(
        "threads-access-token",
        "1234567890",
        "v1.0",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
    .with_polling(ThreadsTransport::POLL_ATTEMPTS, 0.0)
}

#[test]
fn testToString() {
    test_case::to_string(
        "threads://graph.threads.net?user_id=1234567890&api_version=v1.0",
        &create_transport(None),
    );
}

#[rstest]
#[case::d0(chat("Hello!"))]
#[case::d1(image_message())]
fn testSupportedMessages(#[case] message: SharedMessage) {
    test_case::supported_messages(&message, &create_transport(None));
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"))]
fn testUnsupportedMessages(#[case] message: SharedMessage) {
    test_case::unsupported_messages(&message, &create_transport(None));
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"))]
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
fn send_error(transport: &ThreadsTransport, message: &SharedMessage) -> Error {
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
    assert!(
        header_lines(options).contains(&"Authorization: Bearer threads-access-token".to_owned())
    );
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

fn json_status(status: &str) -> Returned {
    Returned::Response(mock_response(
        &format!(r#"{{"id":"container-img","status":"{status}"}}"#),
        200,
    ))
}

fn image_message() -> SharedMessage {
    chat_with(
        "Caption",
        options(ThreadsOptions::default().image_url("https://cdn.example.com/a.jpg")),
    )
}

#[test]
fn testSendTextCreatesContainerAndPublishes() {
    let requests = Arc::new(AtomicUsize::new(0));
    let request = requests.clone();
    let client = callback_client(move |method, url, options| {
        assert_eq!("POST", method);
        assert_authorized(options);
        let body = form_body(options);
        assert_eq!(None, string(&body, "access_token"));

        if request.fetch_add(1, Ordering::SeqCst) == 0 {
            assert_eq!("https://graph.threads.net/v1.0/1234567890/threads", url);
            assert_eq!(Some("TEXT"), string(&body, "media_type").as_deref());
            assert_eq!(Some("Hello Threads"), string(&body, "text").as_deref());

            return json_id("container-1");
        }

        assert_eq!(
            "https://graph.threads.net/v1.0/1234567890/threads_publish",
            url
        );
        assert_eq!(Some("container-1"), string(&body, "creation_id").as_deref());

        json_id("post-99")
    });

    let sent_message = create_transport(Some(client))
        .send(&chat("Hello Threads"))
        .unwrap()
        .unwrap();

    assert_eq!(Some("post-99"), sent_message.get_message_id().as_deref());
    assert_eq!(2, requests.load(Ordering::SeqCst));
}

#[test]
fn testSendImagePollsThenPublishes() {
    let requests = Arc::new(AtomicUsize::new(0));
    let request = requests.clone();
    let client = callback_client(move |method, url, options| {
        assert_authorized(options);
        match request.fetch_add(1, Ordering::SeqCst) {
            0 => {
                let body = form_body(options);
                assert_eq!(Some("IMAGE"), string(&body, "media_type").as_deref());
                assert_eq!(
                    Some("https://cdn.example.com/a.jpg"),
                    string(&body, "image_url").as_deref()
                );
                assert_eq!(None, string(&body, "access_token"));

                json_id("container-img")
            }
            1 => {
                assert_eq!("GET", method);
                assert!(url.contains("/container-img?"), "{url}");

                json_status("FINISHED")
            }
            _ => {
                let body = form_body(options);
                assert_eq!(
                    Some("container-img"),
                    string(&body, "creation_id").as_deref()
                );

                json_id("post-img")
            }
        }
    });

    let sent_message = create_transport(Some(client))
        .send(&image_message())
        .unwrap()
        .unwrap();

    assert_eq!(Some("post-img"), sent_message.get_message_id().as_deref());
    assert_eq!(3, requests.load(Ordering::SeqCst));
}

#[test]
fn testSendRetriesUntilTheContainerIsReady() {
    let status_calls = Arc::new(AtomicUsize::new(0));
    let calls = status_calls.clone();
    let client = callback_client(move |method, url, _| {
        if url.contains("/threads_publish") {
            return json_id("message-1");
        }
        if method == "GET" {
            let status = if calls.fetch_add(1, Ordering::SeqCst) < 2 {
                "IN_PROGRESS"
            } else {
                "FINISHED"
            };
            return json_status(status);
        }

        json_id("container-img")
    });

    let sent_message = create_transport(Some(client))
        .send(&image_message())
        .unwrap()
        .unwrap();

    assert_eq!(Some("message-1"), sent_message.get_message_id().as_deref());
    assert_eq!(3, status_calls.load(Ordering::SeqCst));
}

#[test]
fn testSendThrowsWhenTheContainerFailsToProcess() {
    let client = callback_client(|method, _, _| {
        if method == "GET" {
            return Returned::Response(mock_response(
                r#"{"id":"container-img","status":"ERROR","error_message":"Media download failed"}"#,
                200,
            ));
        }

        json_id("container-img")
    });

    assert_exception(
        "TransportException",
        "Threads container processing failed (status \"ERROR\"): \"Media download failed\"",
        &send_error(&create_transport(Some(client)), &image_message()),
    );
}

#[test]
fn testSendThrowsWhenTheContainerNeverBecomesReady() {
    let client = callback_client(|method, _, _| {
        if method == "GET" {
            return json_status("IN_PROGRESS");
        }

        json_id("container-img")
    });
    let transport = create_transport(Some(client)).with_polling(2, 0.0);

    assert_exception(
        "TransportException",
        "Threads container \"container-img\" did not finish processing in time.",
        &send_error(&transport, &image_message()),
    );
}

#[test]
fn testSendThrowsTransportExceptionOnApiError() {
    let client = responses_client(vec![mock_response(
        r#"{"error":{"message":"bad token","code":190,"fbtrace_id":"abc"}}"#,
        400,
    )]);

    assert_exception(
        "TransportException",
        "Unable to create the Threads media container: HTTP 400, code 190, subcode n/a, fbtrace_id abc (\"bad token\")",
        &send_error(&create_transport(Some(client)), &chat("Hello")),
    );
}
