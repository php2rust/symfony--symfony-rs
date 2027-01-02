//! Upstream: symfony/novu-notifier Tests/NovuTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_novu_notifier::{NovuOptions, NovuTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    json_encode, mock_client, mock_response, recording_client, responses_client,
};
use symfony_notifier::test::messages::{dummy, options, push, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> NovuTransport {
    let transport = NovuTransport::new(
        "9c9ced75881ddc65c033273f466b42d1",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

fn novu_push() -> SharedMessage {
    push(
        "test",
        "{}",
        Some(options(
            NovuOptions::new(
                Some("123"),
                None,
                None,
                Some("test@example.com"),
                None,
                None,
                None,
                PhpArray::from_iter([(
                    "email",
                    Value::Array(PhpArray::from_iter([
                        ("from", Value::from("no-reply@example.com")),
                        ("senderName", Value::from("No-Reply")),
                    ])),
                )]),
                PhpArray::new(),
            )
            .with_context(PhpArray::from_iter([
                ("tenant", Value::from("tenant-id")),
                ("app", Value::from("app-id")),
            ])),
        )),
    )
}

#[rstest]
#[case::d0("novu://host.test", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: NovuTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(novu_push(), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: NovuTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: NovuTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: NovuTransport,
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
fn testWithErrorResponseThrows() {
    let body = json_encode(&Value::Array(PhpArray::from_iter([
        ("error", Value::from("Bad request")),
        (
            "message",
            Value::from("subscriberId under property to is not configured"),
        ),
    ])));
    let client = responses_client(vec![mock_response(&body, 400)]);

    let transport = create_transport(Some(client));

    let error = transport.send(&novu_push()).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .contains("400: \"subscriberId under property to is not configured\"")
    );
}

/// The body of the request for a message with this content.
fn sent_body(content: &str) -> String {
    let (client, requests) = recording_client(|_, _, _| mock_response("{}", 201));
    let novu_options = NovuOptions::new(
        Some("subscriber"),
        None,
        None,
        None,
        None,
        None,
        None,
        PhpArray::new(),
        PhpArray::new(),
    );

    create_transport(Some(client))
        .send(&push("order", content, Some(options(novu_options))))
        .unwrap();

    requests.body()
}

#[test]
fn testTriggerSendsJsonPayload() {
    let body = sent_body(r#"{"order":{"id":42,"paid":false}}"#);

    assert!(body.contains(r#""subscriberId":"subscriber""#), "{body}");
    assert!(
        body.contains(r#""payload":{"order":{"id":42,"paid":false}}"#),
        "{body}"
    );
}

#[test]
fn testEmptyPayloadAndOverridesAreNotSentAsLists() {
    let body = sent_body("[]");

    assert!(body.contains(r#""payload":null"#), "{body}");
    assert!(body.contains(r#""overrides":{}"#), "{body}");
}
