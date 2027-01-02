//! Upstream: symfony/engagespot-notifier Tests/EngagespotTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_engagespot_notifier::{EngagespotOptions, EngagespotTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    assert_transport_exception, mock_client, mock_response, recording_client, responses_client,
};
use symfony_notifier::test::messages::{dummy, options, push, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> EngagespotTransport {
    EngagespotTransport::new(
        "apiKey",
        "TEST",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0(
    "engagespot://api.engagespot.co/2/campaigns?campaign_name=TEST",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: EngagespotTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(push("Hello!", "Symfony Notifier", None), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: EngagespotTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0123456789", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: EngagespotTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0123456789", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: EngagespotTransport,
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

/// A message to everyone.
fn to_everyone() -> SharedMessage {
    push(
        "Hello!",
        "Symfony Notifier",
        Some(options(EngagespotOptions::new(PhpArray::from_iter([(
            "everyone",
            Value::Bool(true),
        )])))),
    )
}

#[test]
fn testSendToEveryone() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r#"{"status":"ok"}"#, 200));

    let sent = create_transport(Some(client))
        .send(&to_everyone())
        .unwrap()
        .unwrap();

    assert!(Value::from("everyone").identical(&requests.json("send_to")));
    assert_eq!(
        "engagespot://api.engagespot.co/2/campaigns?campaign_name=TEST",
        sent.get_transport()
    );
}

#[test]
fn testSendWithResponseWithoutStatus() {
    let client = responses_client(vec![mock_response(
        r#"{"message":"Invalid identifiers"}"#,
        200,
    )]);

    assert_transport_exception(
        "Unable to post the Engagespot message: Invalid identifiers",
        &create_transport(Some(client)),
        &to_everyone(),
    );
}
