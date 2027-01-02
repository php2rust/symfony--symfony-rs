//! Upstream: symfony/primotexto-notifier Tests/PrimotextoTransportTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_primotexto_notifier::PrimotextoTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{mock_client, mock_response, recording_client};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>, from: Option<&str>) -> PrimotextoTransport {
    PrimotextoTransport::new(
        "apiKey",
        from,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("primotexto://api.primotexto.com", create_transport(None, None))]
#[case::d1(
    "primotexto://api.primotexto.com?from=foo",
    create_transport(None, Some("foo"))
)]
fn testToString(#[case] expected: &str, #[case] transport: PrimotextoTransport) {
    test_case::to_string(expected, &transport);
}

#[test]
fn testSupportedMessages() {
    test_case::supported_messages(&sms("0611223344", "Hello!"), &create_transport(None, None));
}

#[rstest]
#[case::d0(chat("Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessages(#[case] message: SharedMessage) {
    test_case::unsupported_messages(&message, &create_transport(None, None));
}

#[rstest]
#[case::d0(chat("Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
) {
    test_case::unsupported_messages_throw(&message, &create_transport(None, None));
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

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) =
        recording_client(|_, _, _| mock_response(r#"{"snapshotId":"1"}"#, 200));

    create_transport(Some(client), None)
        .send(&sms("+33612345678", "0"))
        .unwrap();

    assert!(Value::from("0").identical(&requests.json("message")));
}
