//! Upstream: symfony/line-notify-notifier Tests/LineNotifyTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_line_notify_notifier::LineNotifyTransport;
use rstest::rstest;
use symfony_http_client::{MockResponse, Response};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    assert_transport_exception, json_encode, mock_client, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> LineNotifyTransport {
    let transport =
        LineNotifyTransport::new("testToken", Some(client.unwrap_or_else(mock_client)), None)
            .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

#[rstest]
#[case::d0("linenotify://host.test", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: LineNotifyTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: LineNotifyTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: LineNotifyTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: LineNotifyTransport,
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
    let response: Response = MockResponse::new(
        json_encode(&Value::Array(PhpArray::from_iter([
            ("message", Value::from("testDescription")),
            ("code", Value::from("testErrorCode")),
            ("status", Value::from("testStatus")),
        ]))),
        PhpArray::from_iter([("http_code", Value::from(400))]),
    );
    let transport = create_transport(Some(responses_client(vec![response])));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    // `/testMessage.+testDescription/`.
    let message = error.message();
    let at = message.find("testMessage").expect("testMessage");
    assert!(
        message[at + "testMessage".len() + 1..].contains("testDescription"),
        "{error}"
    );
}

#[test]
fn testSendWhenTheServerCannotBeReached() {
    let client = responses_client(vec![MockResponse::new(
        "",
        PhpArray::from_iter([("error", Value::from("Connection refused"))]),
    )]);

    assert_transport_exception(
        "Could not reach the remote Line server.",
        &create_transport(Some(client)),
        &chat("testMessage"),
    );
}
