//! Upstream: symfony/message-bird-notifier Tests/MessageBirdTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_message_bird_notifier::{MessageBirdOptions, MessageBirdTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    assert_transport_exception, mock_client, mock_response, recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> MessageBirdTransport {
    MessageBirdTransport::new(
        "token",
        "from",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("messagebird://rest.messagebird.com?from=from", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: MessageBirdTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(sms_with("0611223344", "Hello!", "from", Some(options(MessageBirdOptions::new(PhpArray::from_iter([("from", Value::from("foo"))]))))), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: MessageBirdTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: MessageBirdTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: MessageBirdTransport,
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
fn testImmediateDeliveryFailure() {
    let client = responses_client(vec![mock_response(
        r#"{"id":"abc","recipients":{"totalCount":1,"totalDeliveryFailedCount":1}}"#,
        201,
    )]);

    assert_transport_exception(
        "Unable to deliver the SMS.",
        &create_transport(Some(client)),
        &sms("0611223344", "Hello!"),
    );
}

#[test]
fn testPartialDeliveryFailureIsNotReportedAsAFailure() {
    let client = responses_client(vec![mock_response(
        r#"{"id":"abc","recipients":{"totalCount":3,"totalDeliveryFailedCount":1}}"#,
        201,
    )]);
    let message_options =
        MessageBirdOptions::default().group_ids(PhpArray::list([Value::from("group")]));

    let sent = create_transport(Some(client))
        .send(&sms_with(
            "0611223344",
            "Hello!",
            "",
            Some(options(message_options)),
        ))
        .unwrap()
        .unwrap();

    assert_eq!(Some("abc".to_owned()), sent.get_message_id());
}

#[test]
fn testSendKeepsZeroOptionValues() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r#"{"id":"abc"}"#, 201));

    create_transport(Some(client))
        .send(&sms_with(
            "0611223344",
            "Hello!",
            "from",
            Some(options(MessageBirdOptions::default().m_class(0))),
        ))
        .unwrap();

    assert!(requests.body().split('&').any(|field| "mClass=0" == field));
}

#[test]
fn testSendWithErrorWithoutDescription() {
    let client = responses_client(vec![mock_response(r#"{"errors":[{"code":9}]}"#, 422)]);

    assert_transport_exception(
        "Unable to send the SMS: Unknown reason",
        &create_transport(Some(client)),
        &sms("0611223344", "Hello!"),
    );
}
