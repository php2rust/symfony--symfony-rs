//! Upstream: symfony/iqsms-notifier Tests/IqsmsTransportTest.php

use php2rs_rustfony_iqsms_notifier::IqsmsTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    assert_transport_exception, mock_client, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::SharedHttpClient;

fn create_transport(client: Option<SharedHttpClient>) -> IqsmsTransport {
    IqsmsTransport::new(
        "login",
        "password",
        "sender",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("iqsms://api.iqsms.ru?from=sender", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: IqsmsTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: IqsmsTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: IqsmsTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: IqsmsTransport,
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
fn testRequestFailureWithoutReceiptsRaisesATransportException() {
    let client = responses_client(vec![mock_response(r#"{"status":"error"}"#, 503)]);

    assert_transport_exception(
        "",
        &create_transport(Some(client)),
        &sms("0611223344", "Hello"),
    );
}

#[test]
fn testStatusOfTheMessageIsKeptOnHttpErrors() {
    let client = responses_client(vec![mock_response(
        r#"{"messages":[{"status":"invalid mobile phone"}]}"#,
        400,
    )]);

    assert_transport_exception(
        "Unable to send the SMS: \"invalid mobile phone\".",
        &create_transport(Some(client)),
        &sms("0611223344", "Hello"),
    );
}
