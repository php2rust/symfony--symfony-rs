//! Upstream: symfony/sipgate-notifier Tests/SipgateTransportTest.php

use php2rs_rustfony_sipgate_notifier::SipgateTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{mock_client, mock_response, responses_client};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> SipgateTransport {
    SipgateTransport::new(
        "tokenid",
        "token",
        Some("s1"),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("sipgate://api.sipgate.com?senderId=s1", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: SipgateTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("+49123456789", "Hallo!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SipgateTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hallo!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SipgateTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hallo!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SipgateTransport,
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
fn testSendSuccessfully() {
    let client = responses_client(vec![mock_response("", 204)]);
    let transport = create_transport(Some(client));

    let sent_message = transport.send(&sms("+49123456789", "Hallo!")).unwrap();
    assert!(sent_message.is_some());
}

#[rstest]
#[case::d0(
    401,
    "",
    "Unable to send SMS with Sipgate: Error code 401 - tokenId or token is wrong."
)]
#[case::d1(
    402,
    "",
    "Unable to send SMS with Sipgate: Error code 402 - insufficient funds."
)]
#[case::d2(
    403,
    "",
    "Unable to send SMS with Sipgate: Error code 403 - no permission to use sms feature or password must be reset or senderId is wrong."
)]
#[case::d3(415, "", "Unable to send SMS with Sipgate: Error code 415.")]
fn testExceptionIsThrownWhenSendFailed(
    #[case] status_code: i64,
    #[case] content: &str,
    #[case] expected_exception_message: &str,
) {
    let client = responses_client(vec![mock_response(content, status_code)]);
    let transport = create_transport(Some(client));

    let error = transport.send(&sms("+49123456789", "Hallo!")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(error.message().contains(expected_exception_message));
}
