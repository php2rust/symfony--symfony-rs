//! Upstream: symfony/pushover-notifier Tests/PushoverTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_pushover_notifier::{PushoverOptions, PushoverTransport};
use rstest::rstest;
use symfony_notifier::message::{PushMessage, SharedMessage};
use symfony_notifier::notification::Notification;
use symfony_notifier::test::http::{
    Returned, callback_client, json_encode, mock_client, mock_response, recording_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, push};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, http_build_query, text};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> PushoverTransport {
    PushoverTransport::new(
        "userKey",
        "appToken",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("pushover://api.pushover.net", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: PushoverTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(push("Hello!", "World", None), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: PushoverTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: PushoverTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: PushoverTransport,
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

fn expected_body() -> String {
    http_build_query(&PhpArray::from_iter([
        ("message", Value::from("testMessageContent")),
        ("title", Value::from("testMessageSubject")),
        ("token", Value::from("appToken")),
        ("user", Value::from("userKey")),
    ]))
}

/// A client that checks the form body and answers with a request id.
fn checking_client() -> SharedHttpClient {
    let expected_body = expected_body();
    callback_client(move |_method, _url, options| {
        assert_eq!(expected_body, text(at(options, "body")));

        Returned::Response(mock_response(
            &json_encode(&Value::Array(PhpArray::from_iter([
                ("status", Value::Int(1)),
                ("request", Value::from("uuid")),
            ]))),
            200,
        ))
    })
}

#[test]
fn testSendWithOptions() {
    let message_subject = "testMessageSubject";
    let message_content = "testMessageContent";

    let transport = create_transport(Some(checking_client()));

    let sent_message = transport
        .send(&push(message_subject, message_content, None))
        .unwrap()
        .unwrap();

    assert_eq!(Some("uuid".to_owned()), sent_message.get_message_id());
}

#[test]
fn testSendWithNotification() {
    let message_subject = "testMessageSubject";
    let message_content = "testMessageContent";

    let notification = Notification::new(message_subject, &[]);
    notification.content(message_content);
    let push_message: SharedMessage =
        Arc::new(PushMessage::from_notification(&Arc::new(notification)));

    let transport = create_transport(Some(checking_client()));

    let sent_message = transport.send(&push_message).unwrap().unwrap();

    assert_eq!(Some("uuid".to_owned()), sent_message.get_message_id());
}

#[test]
fn testSendKeepsTitleOption() {
    let (client, requests) =
        recording_client(|_, _, _| mock_response(r#"{"status":1,"request":"uuid"}"#, 200));

    create_transport(Some(client))
        .send(&push(
            "testMessageSubject",
            "testMessageContent",
            Some(options(PushoverOptions::default().title("Title option"))),
        ))
        .unwrap();

    let body = requests.body();
    let fields: Vec<&str> = body.split('&').collect();
    assert!(fields.contains(&"title=Title+option"), "{body}");
    assert!(fields.contains(&"message=testMessageContent"), "{body}");
}
