//! Upstream: symfony/instagram-notifier Tests/InstagramTransportTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_instagram_notifier::{InstagramOptions, InstagramTransport};
use rstest::rstest;
use symfony_notifier::Error;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, at, callback_client, header_lines, json_response, mock_client, mock_response,
    responses_client, text,
};
use symfony_notifier::test::messages::{chat_with, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> InstagramTransport {
    InstagramTransport::new(
        "ig-access-token",
        "17841400000000000",
        "v22.0",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
    .with_polling(InstagramTransport::POLL_ATTEMPTS, 0.0)
}

#[test]
fn testToString() {
    test_case::to_string(
        "instagram://graph.instagram.com?user_id=17841400000000000&api_version=v22.0",
        &create_transport(None),
    );
}

#[rstest]
#[case::d0(image_message())]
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
fn send_error(transport: &InstagramTransport, message: &SharedMessage) -> Error {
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
    assert!(header_lines(options).contains(&"Authorization: Bearer ig-access-token".to_owned()));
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
        &format!(r#"{{"id":"container-1","status_code":"{status}"}}"#),
        200,
    ))
}

fn image_message() -> SharedMessage {
    chat_with(
        "Caption",
        options(InstagramOptions::default().image_url("https://cdn.example.com/a.jpg")),
    )
}

#[test]
fn testSendImageCreatesContainerPollsAndPublishes() {
    let requests = Arc::new(AtomicUsize::new(0));
    let request = requests.clone();
    let client = callback_client(move |method, url, options| {
        assert_authorized(options);
        match request.fetch_add(1, Ordering::SeqCst) {
            0 => {
                assert_eq!("POST", method);
                assert_eq!(
                    "https://graph.instagram.com/v22.0/17841400000000000/media",
                    url
                );
                let body = form_body(options);
                assert_eq!(
                    Some("https://cdn.example.com/photo.jpg"),
                    string(&body, "image_url").as_deref()
                );
                assert_eq!(
                    Some("A Darkwood publication"),
                    string(&body, "caption").as_deref()
                );
                assert_eq!(None, string(&body, "access_token"));

                json_id("container-1")
            }
            1 => {
                assert_eq!("GET", method);

                json_status("FINISHED")
            }
            _ => {
                assert_eq!("POST", method);
                assert_eq!(
                    "https://graph.instagram.com/v22.0/17841400000000000/media_publish",
                    url
                );
                let body = form_body(options);
                assert_eq!(Some("container-1"), string(&body, "creation_id").as_deref());
                assert_eq!(None, string(&body, "access_token"));

                json_id("media-42")
            }
        }
    });
    let message = chat_with(
        "A Darkwood publication",
        options(InstagramOptions::default().image_url("https://cdn.example.com/photo.jpg")),
    );

    let sent_message = create_transport(Some(client))
        .send(&message)
        .unwrap()
        .unwrap();

    assert_eq!(Some("media-42"), sent_message.get_message_id().as_deref());
    assert_eq!(3, requests.load(Ordering::SeqCst));
}

#[test]
fn testSendReelUsesVideoUrlAndShareToFeed() {
    let request = AtomicUsize::new(0);
    let client =
        callback_client(
            move |_, _, options| match request.fetch_add(1, Ordering::SeqCst) {
                0 => {
                    let body = form_body(options);
                    assert_eq!(Some("REELS"), string(&body, "media_type").as_deref());
                    assert_eq!(
                        Some("https://cdn.example.com/reel.mp4"),
                        string(&body, "video_url").as_deref()
                    );
                    assert_eq!(Some("true"), string(&body, "share_to_feed").as_deref());
                    assert_eq!(None, string(&body, "access_token"));

                    json_id("reel-container")
                }
                1 => json_status("FINISHED"),
                _ => json_id("reel-media"),
            },
        );
    let message = chat_with(
        "Reel caption",
        options(
            InstagramOptions::default()
                .video_url("https://cdn.example.com/reel.mp4")
                .share_to_feed(true),
        ),
    );

    let sent_message = create_transport(Some(client))
        .send(&message)
        .unwrap()
        .unwrap();

    assert_eq!(Some("reel-media"), sent_message.get_message_id().as_deref());
}

#[test]
fn testSendRetriesUntilTheContainerIsReady() {
    let status_calls = Arc::new(AtomicUsize::new(0));
    let calls = status_calls.clone();
    let client = callback_client(move |method, url, _| {
        if url.contains("/media_publish") {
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

        json_id("container-1")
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
                r#"{"id":"container-1","status_code":"ERROR","error_message":"Media download failed"}"#,
                200,
            ));
        }

        json_id("container-1")
    });

    assert_exception(
        "TransportException",
        "Instagram container processing failed (status \"ERROR\"): \"Media download failed\"",
        &send_error(&create_transport(Some(client)), &image_message()),
    );
}

#[test]
fn testSendThrowsWhenTheContainerNeverBecomesReady() {
    let client = callback_client(|method, _, _| {
        if method == "GET" {
            return json_status("IN_PROGRESS");
        }

        json_id("container-1")
    });
    let transport = create_transport(Some(client)).with_polling(2, 0.0);

    assert_exception(
        "TransportException",
        "Instagram container \"container-1\" did not finish processing in time.",
        &send_error(&transport, &image_message()),
    );
}

#[test]
fn testSendRejectsANonHttpsMediaUrl() {
    let message = chat_with(
        "Caption",
        options(InstagramOptions::default().image_url("http://cdn.example.com/a.jpg")),
    );

    assert_exception(
        "InvalidArgumentException",
        "Instagram \"image_url\" must be a public HTTPS URL.",
        &send_error(&create_transport(None), &message),
    );
}

#[test]
fn testSendThrowsTransportExceptionOnApiError() {
    let client = responses_client(vec![mock_response(
        r#"{"error":{"message":"unsupported format","code":100,"error_subcode":2207051,"fbtrace_id":"xyz"}}"#,
        400,
    )]);

    assert_exception(
        "TransportException",
        "Unable to create the Instagram media container: HTTP 400, code 100, subcode 2207051, fbtrace_id xyz (\"unsupported format\")",
        &send_error(&create_transport(Some(client)), &image_message()),
    );
}
