//! Upstream: symfony/go-ip-notifier Tests/GoIpTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_go_ip_notifier::{GoIpOptions, GoIpTransport};
use rstest::rstest;
use symfony_http_client::{MockBody, MockResponse, Response};
use symfony_notifier::message::{SharedMessage, SmsMessage};
use symfony_notifier::test::http::{
    Returned, callback_client, mock_client, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> GoIpTransport {
    let transport = GoIpTransport::new(
        "user",
        "pass",
        4,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test")).set_port(Some(4000));
    transport
}

/// `$message = new SmsMessage('0611223344', 'Hello!');
/// $message->options((new GoIpOptions())->setSimSlot(3));`
fn sms_with_sim_slot() -> SharedMessage {
    let message = sms("0611223344", "Hello!");
    message
        .downcast_ref::<SmsMessage>()
        .unwrap()
        .set_options(options(GoIpOptions::default().set_sim_slot(3)));
    message
}

#[rstest]
#[case::d0("goip://host.test:4000?sim_slot=4", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: GoIpTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms_with_sim_slot(), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: GoIpTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: GoIpTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: GoIpTransport,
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

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\TransportException";

#[test]
fn testSendMessage() {
    let message_id = "dj282jjs8";
    let success_reply = format!("Sending,L5 Send SMS to:0123; ID:{message_id}");

    let mock_client = responses_client(vec![mock_response(&success_reply, 200)]);
    let sent_message = create_transport(Some(mock_client))
        .send(&sms("0123", "Test"))
        .unwrap()
        .unwrap();

    assert_eq!(Some(message_id.to_owned()), sent_message.get_message_id());
}

#[rstest]
#[case::d0("ERROR,L10 GSM logout")]
fn testSendMessageWithUnsuccessfulReplyFromGoipThrows(#[case] goip_error: &str) {
    let mock_client = responses_client(vec![mock_response(goip_error, 200)]);

    let error = create_transport(Some(mock_client))
        .send(&sms("1", "Test"))
        .unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(error.message().contains(&format!(
        "Could not send the message through GoIP. Response: \"{goip_error}\"."
    )));
}

#[test]
fn testSendMessageWithSuccessfulReplyButNoMessageIdThrows() {
    let mis_formed_reply = "Sending,L5 Send SMS to:0123";

    let mock_client = responses_client(vec![mock_response(mis_formed_reply, 200)]);

    let error = create_transport(Some(mock_client))
        .send(&sms("0123", "Test"))
        .unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(error.message().contains(&format!(
        "Could not extract the message id from the GoIP response: \"{mis_formed_reply}\"."
    )));
}

fn send_failure_client(case: &str) -> SharedHttpClient {
    if case == "unreachable_server" {
        return callback_client(|_method, url, _options| {
            let error = format!("Could not resolve host for \"{url}\".");
            Returned::Response(MockResponse::new(
                "",
                PhpArray::from_iter([("error", Value::from(error))]),
            ))
        });
    }
    let response: Response = MockResponse::new(
        MockBody::pieces([""]),
        PhpArray::from_iter([("http_code", Value::from(200))]),
    );
    responses_client(vec![response])
}

#[rstest]
#[case::unreachable_server("unreachable_server")]
#[case::success_body_read_failure("success_body_read_failure")]
fn testSendFailureDoesNotExposeCredentials(#[case] case: &str) {
    let transport = GoIpTransport::new(
        "user",
        "secretPassword",
        4,
        Some(send_failure_client(case)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));

    let error = transport
        .send(&sms("0611223344", "testMessage"))
        .expect_err("The transport should have thrown.");
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretPassword"), "{e}");
        current = e.source();
    }
}
