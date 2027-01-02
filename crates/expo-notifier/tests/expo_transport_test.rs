//! Upstream: symfony/expo-notifier Tests/ExpoTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_expo_notifier::{ExpoOptions, ExpoTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{mock_client, mock_response, recording_client};
use symfony_notifier::test::messages::{dummy, options, push, sms};
use symfony_notifier::test::{TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> ExpoTransport {
    ExpoTransport::new(
        Some("token"),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("expo://exp.host/--/api/v2/push/send", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: ExpoTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(push("Hello!", "Symfony Notifier", None), create_transport(None))]
#[case::d1(
    push(
        "Hello!",
        "Symfony Notifier",
        Some(options(ExpoOptions::new(
            "ExponentPushToken[xxx]",
            PhpArray::new(),
            PhpArray::new()
        )))
    ),
    create_transport(None)
)]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: ExpoTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0670802161", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: ExpoTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0670802161", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: ExpoTransport,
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
fn testMessageWithForeignOptionsIsNotSupported() {
    let message = push(
        "Hello!",
        "Symfony Notifier",
        Some(options(TestOptions::default())),
    );

    assert!(!create_transport(None).supports(&*message));
}

const SENT: &str = r#"{"data":{"status":"ok","id":"abc"}}"#;

fn expo_options() -> ExpoOptions {
    ExpoOptions::new("ExponentPushToken[xxx]", PhpArray::new(), PhpArray::new())
}

fn send(transport: &ExpoTransport, expo_options: ExpoOptions) {
    transport
        .send(&push(
            "Hello!",
            "Symfony Notifier",
            Some(options(expo_options)),
        ))
        .unwrap();
}

#[test]
fn testSendKeepsZeroValuedOptions() {
    let (client, requests) = recording_client(|_, _, _| mock_response(SENT, 200));

    send(
        &create_transport(Some(client)),
        expo_options().badge(0).ttl(0),
    );

    assert!(Value::Int(0).identical(&requests.json("badge")));
    assert!(Value::Int(0).identical(&requests.json("ttl")));
}

#[test]
fn testSendKeepsTitleAndBodyOptions() {
    let (client, requests) = recording_client(|_, _, _| mock_response(SENT, 200));
    let transport = create_transport(Some(client));

    send(&transport, expo_options());

    assert!(Value::from("Hello!").identical(&requests.json("title")));
    assert!(Value::from("Symfony Notifier").identical(&requests.json("body")));

    send(
        &transport,
        expo_options().title("Title option").body("Body option"),
    );

    assert!(Value::from("Title option").identical(&requests.json("title")));
    assert!(Value::from("Body option").identical(&requests.json("body")));
}
