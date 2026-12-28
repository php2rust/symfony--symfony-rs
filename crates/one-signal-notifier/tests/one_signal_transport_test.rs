//! Upstream: symfony/one-signal-notifier Tests/OneSignalTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_one_signal_notifier::{OneSignalOptions, OneSignalTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, json_body, json_response, mock_client, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, push, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

const APP_ID: &str = "9fb175f0-0b32-4e99-ae97-bd228b9eb246";
const RECIPIENT_ID: &str = "ea345989-d273-4f21-a33b-0c006efc5edb";

fn create_transport(
    client: Option<SharedHttpClient>,
    recipient_id: Option<&str>,
) -> OneSignalTransport {
    OneSignalTransport::new(
        APP_ID,
        "api_key",
        recipient_id,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0(
    "onesignal://9fb175f0-0b32-4e99-ae97-bd228b9eb246@onesignal.com",
    create_transport(None, None)
)]
#[case::d1(
    "onesignal://9fb175f0-0b32-4e99-ae97-bd228b9eb246@onesignal.com?recipientId=ea345989-d273-4f21-a33b-0c006efc5edb",
    create_transport(None, Some(RECIPIENT_ID))
)]
fn testToString(#[case] expected: &str, #[case] transport: OneSignalTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(
    push("Hello", "World", None),
    create_transport(None, Some(RECIPIENT_ID))
)]
#[case::d1(push("Hello", "World", Some(options(OneSignalOptions::default().recipient(RECIPIENT_ID)))), create_transport(None, None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: OneSignalTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None, None))]
#[case::d1(chat("Hello!"), create_transport(None, None))]
#[case::d2(dummy(), create_transport(None, None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: OneSignalTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None, None))]
#[case::d1(chat("Hello!"), create_transport(None, None))]
#[case::d2(dummy(), create_transport(None, None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: OneSignalTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    let transport = create_transport(None, None);

    let custom_host = test_case::CUSTOM_HOST;
    transport.set_host(Some(custom_host));

    assert_eq!(
        format!("onesignal://{APP_ID}@{custom_host}"),
        transport.to_string()
    );
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None, None));
}

#[test]
fn testCanSetCustomHostAndPort() {
    let transport = create_transport(None, None);

    let custom_host = test_case::CUSTOM_HOST;
    let custom_port = test_case::CUSTOM_PORT;
    transport.set_host(Some(custom_host));
    transport.set_port(Some(custom_port));

    assert_eq!(
        format!("onesignal://{APP_ID}@{custom_host}:{custom_port}"),
        transport.to_string()
    );
}

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\TransportException";

#[test]
fn testSendThrowsWithoutRecipient() {
    let transport = create_transport(None, None);

    let error = transport.send(&push("Hello", "World", None)).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
    assert!(error.message().contains(
        "The \"Symfony\\Component\\Notifier\\Bridge\\OneSignal\\OneSignalTransport\" transport should have configured `defaultRecipientId` via DSN or provided with message options."
    ));
}

#[test]
fn testSendWithErrorResponseThrows() {
    let client = responses_client(vec![json_response(
        &Value::Array(PhpArray::from_iter([(
            "errors",
            Value::Array(PhpArray::list([Value::from(
                "Message Notifications must have English language content",
            )])),
        )])),
        400,
    )]);

    let transport = create_transport(Some(client), Some(RECIPIENT_ID));

    let error = transport.send(&push("Hello", "World", None)).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(
        error
            .message()
            .contains("Message Notifications must have English language content")
    );
}

#[test]
fn testSendWithErrorResponseThrowsWhenAllUnsubscribed() {
    let client = responses_client(vec![json_response(
        &Value::Array(PhpArray::from_iter([
            ("id", Value::from("")),
            ("recipients", Value::Int(0)),
            (
                "errors",
                Value::Array(PhpArray::list([Value::from(
                    "All included players are not subscribed",
                )])),
            ),
        ])),
        200,
    )]);

    let transport = create_transport(Some(client), Some(RECIPIENT_ID));

    let error = transport.send(&push("Hello", "World", None)).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(
        error
            .message()
            .contains("All included players are not subscribed")
    );
}

/// A client that checks the sent JSON body and answers with an id.
fn checking_client(expected_body: Value) -> SharedHttpClient {
    callback_client(move |_method, _url, options| {
        // `assertJsonStringEqualsJsonString()`.
        let sent = json_body(options);
        assert!(
            php2rs_compatibility_tools::value::compare::loose_equals(&expected_body, &sent),
            "{expected_body:?} != {sent:?}"
        );

        Returned::Response(json_response(
            &Value::Array(PhpArray::from_iter([
                ("id", Value::from("b98881cc-1e94-4366-bbd9-db8f3429292b")),
                ("recipients", Value::Int(1)),
                ("external_id", Value::Null),
            ])),
            200,
        ))
    })
}

fn en(text: &str) -> Value {
    Value::Array(PhpArray::from_iter([("en", Value::from(text))]))
}

#[test]
fn testSend() {
    let expected_body = Value::Array(PhpArray::from_iter([
        ("app_id", Value::from(APP_ID)),
        ("headings", en("Hello")),
        ("contents", en("World")),
        (
            "include_subscription_ids",
            Value::Array(PhpArray::list([Value::from(RECIPIENT_ID)])),
        ),
    ]));

    let transport = create_transport(Some(checking_client(expected_body)), Some(RECIPIENT_ID));

    let sent_message = transport
        .send(&push("Hello", "World", None))
        .unwrap()
        .unwrap();

    assert_eq!(
        Some("b98881cc-1e94-4366-bbd9-db8f3429292b".to_owned()),
        sent_message.get_message_id()
    );
}

#[test]
fn testSendExternalIds() {
    let expected_body = Value::Array(PhpArray::from_iter([
        ("app_id", Value::from(APP_ID)),
        ("headings", en("Hello")),
        ("contents", en("World")),
        (
            "include_aliases",
            Value::Array(PhpArray::from_iter([(
                "external_id",
                Value::Array(PhpArray::list([Value::from(RECIPIENT_ID)])),
            )])),
        ),
        ("target_channel", Value::from("push")),
    ]));

    let transport = create_transport(Some(checking_client(expected_body)), Some(RECIPIENT_ID));

    let options_ = OneSignalOptions::default().is_external_user_id(true);

    let sent_message = transport
        .send(&push("Hello", "World", Some(options(options_))))
        .unwrap()
        .unwrap();

    assert_eq!(
        Some("b98881cc-1e94-4366-bbd9-db8f3429292b".to_owned()),
        sent_message.get_message_id()
    );
}
