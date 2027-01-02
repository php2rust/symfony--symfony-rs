//! Upstream: symfony/infobip-notifier Tests/InfobipTransportTest.php

use php2rs_rustfony_infobip_notifier::InfobipTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    assert_transport_exception, mock_client, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient};

fn create_transport(client: Option<SharedHttpClient>) -> InfobipTransport {
    let transport = InfobipTransport::new(
        "authtoken",
        "0611223344",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

#[rstest]
#[case::d0("infobip://host.test?from=0611223344", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: InfobipTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: InfobipTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: InfobipTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: InfobipTransport,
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
fn testRejectedSmsIsNotReportedAsSent() {
    let client = responses_client(vec![mock_response(
        r#"{"messages":[{"status":{"groupId":5,"groupName":"REJECTED","name":"REJECTED_ROUTE_NOT_AVAILABLE"}}]}"#,
        200,
    )]);

    assert_transport_exception(
        "REJECTED_ROUTE_NOT_AVAILABLE",
        &create_transport(Some(client)),
        &sms("+33612345678", "Alert"),
    );
}
