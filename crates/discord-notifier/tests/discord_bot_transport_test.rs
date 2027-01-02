//! Upstream: symfony/discord-notifier Tests/DiscordBotTransportTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_discord_notifier::{DiscordBotTransport, DiscordOptions};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, assert_transport_exception, callback_client, json_response, mock_client,
    mock_response, recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> DiscordBotTransport {
    let transport =
        DiscordBotTransport::new("testToken", Some(client.unwrap_or_else(mock_client)), None)
            .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

#[rstest]
#[case::d0("discord+bot://host.test", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: DiscordBotTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat_with("Hello!", options(DiscordOptions::new(PhpArray::from_iter([("recipient_id", Value::from("channel_id"))])))), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: DiscordBotTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: DiscordBotTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: DiscordBotTransport,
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
fn testSendThrowsWithoutRecipientId() {
    let transport = create_transport(None);
    let error = transport.send(&chat("testMessage")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
    assert_eq!(
        "Missing configured recipient id on Discord message.",
        error.message()
    );
}

#[test]
fn testSendWithErrorResponseThrows() {
    let response = json_response(
        &Value::Array(PhpArray::from_iter([
            ("message", Value::from("testDescription")),
            ("code", Value::from("testErrorCode")),
        ])),
        400,
    );
    let transport = create_transport(Some(responses_client(vec![response])));

    let error = transport
        .send(&chat_with(
            "testMessage",
            options(DiscordOptions::default().recipient("channel_id")),
        ))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    let message = error.message();
    let description = message.find("testDescription").unwrap();
    assert!(message[description + "testDescription".len() + 1..].contains("testErrorCode"));
}

#[rstest]
#[case::d0("1234567890", "https://host.test/api/channels/1234567890/messages")]
#[case::d1(
    "../guilds/1111/prune#",
    "https://host.test/api/channels/..%2Fguilds%2F1111%2Fprune%23/messages"
)]
#[case::d2(
    "1234567890/invites?",
    "https://host.test/api/channels/1234567890%2Finvites%3F/messages"
)]
fn testSendPutsTheRecipientIdInOnePathSegment(
    #[case] recipient_id: &str,
    #[case] expected_url: &str,
) {
    let requested_url = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&requested_url);
    let client = callback_client(move |_, url, _| {
        *seen.lock().unwrap() = Some(url.to_owned());
        Returned::Response(json_response(
            &Value::Array(PhpArray::from_iter([("id", Value::from("1"))])),
            200,
        ))
    });
    let transport = create_transport(Some(client));
    transport
        .send(&chat_with(
            "testMessage",
            options(DiscordOptions::default().recipient(recipient_id)),
        ))
        .unwrap();
    assert_eq!(
        Some(expected_url.to_owned()),
        *requested_url.lock().unwrap()
    );
}

#[rstest]
#[case::d0(".")]
#[case::d1("..")]
fn testSendThrowsWhenTheRecipientIdIsADotSegment(#[case] recipient_id: &str) {
    let transport = create_transport(None);
    let error = transport
        .send(&chat_with(
            "testMessage",
            options(DiscordOptions::default().recipient(recipient_id)),
        ))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert!(error.message().contains("is not a valid recipient id"));
}

#[test]
fn testSendPreservesZeroContent() {
    let (client, requests) = recording_client(|_, _, _| mock_response("[]", 200));

    create_transport(Some(client))
        .send(&chat_with(
            "0",
            options(DiscordOptions::default().recipient("channel_id")),
        ))
        .unwrap();

    assert_eq!(r#"{"content":"0"}"#, requests.body());
}

#[test]
fn testSendReportsNestedValidationErrors() {
    let client = responses_client(vec![mock_response(
        r#"{"message":"Invalid Form Body","errors":{"content":{"_errors":[{"message":"Content is too long."}]}}}"#,
        400,
    )]);

    assert_transport_exception(
        r#"(message: Invalid Form Body errors: {"content":{"_errors":[{"message":"Content is too long."}]}})"#,
        &create_transport(Some(client)),
        &chat_with(
            "testMessage",
            options(DiscordOptions::default().recipient("channel_id")),
        ),
    );
}
