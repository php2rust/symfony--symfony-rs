//! Upstream: symfony/slack-notifier Tests/SlackTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_slack_notifier::block::{SlackPlainTextInputBlock, SlackSectionBlock};
use php2rs_rustfony_slack_notifier::{SlackOptions, SlackSentMessage, SlackTransport};
use rstest::rstest;
use symfony_notifier::Notification;
use symfony_notifier::message::{ChatMessage, MessageOptionsInterface, SentMessage, SharedMessage};
use symfony_notifier::test::http::{
    Returned, callback_client, header_lines, json_body, mock_client, mock_response,
    recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> SlackTransport {
    create_transport_for(client, None)
}

fn create_transport_for(client: Option<SharedHttpClient>, channel: Option<&str>) -> SlackTransport {
    SlackTransport::new(
        "xoxb-TestToken",
        channel,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

/// `assertJsonStringEqualsJsonString($expected, $options['body'])`.
fn assert_json_body(expected: &str, options: &PhpArray) {
    let expected =
        php2rs_compatibility_tools::value::json::decode_assoc(expected.as_bytes(), 512, false)
            .unwrap();
    let actual = json_body(options);
    assert!(
        loose_equals(&expected, &actual),
        "{expected:?} != {actual:?}"
    );
}

fn ok_response() -> Returned {
    Returned::Response(mock_response(
        r#"{"ok":true,"ts":"1503435956.000247","channel":"C123456"}"#,
        200,
    ))
}

fn transport_error(error: &symfony_notifier::Error) {
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
}

#[rstest]
#[case::d0("slack://slack.com", create_transport(None))]
#[case::d1(
    "slack://slack.com?channel=test+Channel",
    create_transport_for(None, Some("test Channel"))
)]
fn testToString(#[case] expected: &str, #[case] transport: SlackTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SlackTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SlackTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SlackTransport,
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
fn testInstatiatingWithAnInvalidSlackTokenThrowsInvalidArgumentException() {
    let error =
        SlackTransport::new("token", Some("testChannel"), Some(mock_client()), None).unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "A valid Slack token needs to start with \"xoxb-\", \"xoxp-\" or \"xoxa-2\". See https://api.slack.com/authentication/token-types for further information.",
        error.message()
    );
}

#[test]
fn testSendWithEmptyArrayResponseThrowsTransportException() {
    let client = responses_client(vec![mock_response("[]", 500)]);
    let transport = create_transport_for(Some(client), Some("testChannel"));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    transport_error(&error);
}

#[test]
fn testSendWithErrorResponseThrowsTransportException() {
    let client = responses_client(vec![mock_response(r#"{"error":"testErrorCode"}"#, 400)]);
    let transport = create_transport_for(Some(client), Some("testChannel"));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    transport_error(&error);
    assert!(error.message().contains("testErrorCode"));
}

#[test]
fn testSendWithOptions() {
    let client = callback_client(|_method, _url, options| {
        assert_json_body(r#"{"channel":"testChannel","text":"testMessage"}"#, options);
        ok_response()
    });
    let transport = create_transport_for(Some(client), Some("testChannel"));

    let sent_message = transport.send(&chat("testMessage")).unwrap().unwrap();

    assert_eq!(
        Some("1503435956.000247".to_owned()),
        sent_message.get_message_id()
    );
    let slack_sent_message = SlackSentMessage::from_sent(&sent_message).unwrap();
    assert_eq!("C123456", slack_sent_message.get_channel_id());
}

#[test]
fn testSendWithNotification() {
    let notification = Arc::new(Notification::new("testMessage", &[]));
    let chat_message: SharedMessage = Arc::new(ChatMessage::from_notification(&notification));
    let options = SlackOptions::from_notification(&notification);

    let mut expected = PhpArray::new();
    expected.insert(
        "blocks",
        options.to_array().get(&"blocks".into()).cloned().unwrap(),
    );
    expected.insert("channel", Value::from("testChannel"));
    expected.insert("text", Value::from("testMessage"));
    let expected = php2rs_compatibility_tools::value::json::encode(&Value::Array(expected), 0, 512)
        .unwrap()
        .json
        .unwrap();

    let client = callback_client(move |_method, _url, options| {
        assert_json_body(&expected, options);
        ok_response()
    });
    let transport = create_transport_for(Some(client), Some("testChannel"));

    let sent_message = transport.send(&chat_message).unwrap().unwrap();

    assert_eq!(
        Some("1503435956.000247".to_owned()),
        sent_message.get_message_id()
    );
}

#[rstest]
#[case::d0(true)]
#[case::d1(false)]
fn testSendWithBooleanOptionValue(#[case] value: bool) {
    let options = SlackOptions::default()
        .as_user(value)
        .link_names(value)
        .mrkdwn(value)
        .unfurl_links(value)
        .unfurl_media(value);
    let notification = Arc::new(Notification::new("testMessage", &[]));
    let chat_message = ChatMessage::from_notification(&notification);
    chat_message.set_options(Arc::new(options));
    let chat_message: SharedMessage = Arc::new(chat_message);

    let expected = format!(
        r#"{{"as_user":{value},"channel":"testChannel","link_names":{value},"mrkdwn":{value},"text":"testMessage","unfurl_links":{value},"unfurl_media":{value}}}"#
    );
    let client = callback_client(move |_method, _url, options| {
        assert_json_body(&expected, options);
        ok_response()
    });
    let transport = create_transport_for(Some(client), Some("testChannel"));

    transport.send(&chat_message).unwrap();
}

#[test]
fn testSendWith200ResponseButNotOk() {
    let client = callback_client(|_method, _url, options| {
        assert_json_body(r#"{"channel":"testChannel","text":"testMessage"}"#, options);
        Returned::Response(mock_response(
            r#"{"ok":false,"error":"testErrorCode"}"#,
            200,
        ))
    });
    let transport = create_transport_for(Some(client), Some("testChannel"));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    transport_error(&error);
}

#[test]
fn testSendIncludesContentTypeWithCharset() {
    let client = callback_client(|_method, _url, options| {
        assert!(
            header_lines(options)
                .contains(&"Content-Type: application/json; charset=utf-8".to_owned())
        );
        ok_response()
    });
    let transport = create_transport(Some(client));

    transport.send(&chat("testMessage")).unwrap();
}

#[test]
fn testSendWithErrorsIncluded() {
    let client = responses_client(vec![mock_response(
        r#"{"ok":false,"error":"invalid_blocks","errors":["no more than 50 items allowed [json-pointer:\/blocks]"]}"#,
        200,
    )]);
    let transport = create_transport_for(Some(client), Some("testChannel"));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    transport_error(&error);
    assert_eq!(
        "Unable to post the Slack message: \"invalid_blocks\" (no more than 50 items allowed [json-pointer:/blocks]).",
        error.message()
    );
}

#[test]
fn testUpdateMessage() {
    let sent_message =
        SlackSentMessage::new(chat("Hello"), "slack", "C123456", "1503435956.000247");
    let chat_message: SharedMessage = Arc::new(
        sent_message
            .get_update_message("Hello World", PhpArray::new())
            .unwrap(),
    );

    let client = callback_client(|_method, url, options| {
        assert_json_body(
            r#"{"channel":"C123456","ts":"1503435956.000247","text":"Hello World"}"#,
            options,
        );
        assert!(url.ends_with("chat.update"));
        ok_response()
    });
    let transport = create_transport_for(Some(client), Some("another-channel"));

    let sent_message: SentMessage = transport.send(&chat_message).unwrap().unwrap();

    assert_eq!(
        Some("1503435956.000247".to_owned()),
        sent_message.get_message_id()
    );
}

#[test]
fn testSlackTransportSendsMessageWithInputBlock() {
    let mut section = SlackSectionBlock::new();
    section.text("testMessage", true, true, false);
    let input = SlackPlainTextInputBlock::new(
        "Time spent",
        "time_spent_input",
        Some("Enter some text here"),
    )
    .unwrap();
    let slack_options = SlackOptions::default()
        .block(&section)
        .unwrap()
        .block(&input)
        .unwrap();

    let client = callback_client(|_method, _url, options| {
        assert_json_body(
            r#"{
                "blocks": [
                    {"type": "section", "text": {"type": "mrkdwn", "text": "testMessage", "verbatim": false}},
                    {
                        "type": "input",
                        "element": {
                            "type": "plain_text_input",
                            "action_id": "time_spent_input",
                            "placeholder": {"type": "plain_text", "text": "Enter some text here"}
                        },
                        "label": {"type": "plain_text", "text": "Time spent"}
                    }
                ],
                "channel": "testChannel",
                "text": "testMessage"
            }"#,
            options,
        );
        ok_response()
    });
    let transport = create_transport_for(Some(client), Some("testChannel"));

    let sent_message = transport
        .send(&chat_with("testMessage", options(slack_options)))
        .unwrap()
        .unwrap();

    assert_eq!(
        Some("1503435956.000247".to_owned()),
        sent_message.get_message_id()
    );
}

#[test]
fn testScheduleMessage() {
    let post_at = DateTime::new(DateTimeImmutable::new("+1 day", None).unwrap());
    let timestamp = post_at.get().get_timestamp();
    let (client, requests) = recording_client(|_, _, _| {
        mock_response(
            r#"{"ok":true,"channel":"C123456","scheduled_message_id":"Q1298393284"}"#,
            200,
        )
    });
    let transport = create_transport_for(Some(client), Some("testChannel"));

    let sent = transport
        .send(&chat_with(
            "testMessage",
            options(SlackOptions::default().post_at(&post_at)),
        ))
        .unwrap()
        .unwrap();

    assert!(requests.lines()[0].ends_with("chat.scheduleMessage"));
    assert_eq!(
        format!(r#"{{"post_at":{timestamp},"channel":"testChannel","text":"testMessage"}}"#),
        requests.body()
    );
    assert_eq!(Some("Q1298393284".to_owned()), sent.get_message_id());
    let sent = SlackSentMessage::from_sent(&sent);
    assert_eq!(
        Some("C123456".to_owned()),
        sent.map(|sent| sent.get_channel_id())
    );
}
