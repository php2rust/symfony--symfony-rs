//! Upstream: symfony/pager-duty-notifier Tests/PagerDutyTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_pager_duty_notifier::{PagerDutyOptions, PagerDutyTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    assert_transport_exception, mock_client, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, push, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient};

fn create_transport(client: Option<SharedHttpClient>) -> PagerDutyTransport {
    let transport =
        PagerDutyTransport::new("testToken", Some(client.unwrap_or_else(mock_client)), None)
            .unwrap();
    transport.set_host(Some("test.pagerduty.com"));
    transport
}

fn pager_duty_push(event_action: &str, options_: PhpArray) -> SharedMessage {
    push(
        "Source",
        "Summary",
        Some(options(
            PagerDutyOptions::new(
                "e93facc04764012d7bfb002500d5d1a6",
                event_action,
                "info",
                options_,
            )
            .unwrap(),
        )),
    )
}

#[rstest]
#[case::d0("pagerduty://test.pagerduty.com", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: PagerDutyTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(push("Source", "Summary", None), create_transport(None))]
#[case::d1(pager_duty_push("trigger", PhpArray::new()), create_transport(None))]
#[case::d2(pager_duty_push("acknowledge", PhpArray::from_iter([("dedup_key", Value::from("srv01/test"))])), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: PagerDutyTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(chat("Hello!"), create_transport(None))]
#[case::d2(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: PagerDutyTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(chat("Hello!"), create_transport(None))]
#[case::d2(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: PagerDutyTransport,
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
    let body = r#"{"status":"invalid event","message":"Event object is invalid","errors":["Length of 'routing_key' is incorrect (should be 32 characters)"]}"#;
    let client = responses_client(vec![mock_response(body, 400)]);

    assert_transport_exception(
        &format!("Unable to post the PagerDuty message: \"{body}\"."),
        &create_transport(Some(client)),
        &push("Source", "Summary", None),
    );
}
