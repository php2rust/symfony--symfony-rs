//! Upstream: symfony/line-bot-notifier Tests/LineBotTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_line_bot_notifier::{LineBotOptions, LineBotTransport};
use rstest::rstest;
use symfony_http_client::{MockResponse, Response};
use symfony_notifier::message::{MessageOptionsInterface as _, SharedMessage};
use symfony_notifier::test::http::{
    Returned, callback_client, json_body, json_encode, json_response, mock_client, responses_client,
};
use symfony_notifier::test::messages::{chat, chat_with, dummy, options, sms};
use symfony_notifier::test::{TestOptions, assert_same_array, transport_test_case as test_case};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> LineBotTransport {
    let transport = LineBotTransport::new(
        "testToken",
        "testReceiver",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

#[rstest]
#[case::d0("linebot://host.test?receiver=testReceiver", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: LineBotTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(
    chat_with("Hello!", options(LineBotOptions::default())),
    create_transport(None)
)]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: LineBotTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: LineBotTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: LineBotTransport,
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
    let response: Response = MockResponse::new(
        json_encode(&Value::Array(PhpArray::from_iter([(
            "message",
            Value::from("testDescription"),
        )]))),
        PhpArray::from_iter([("http_code", Value::from(400))]),
    );
    let transport = create_transport(Some(responses_client(vec![response])));

    let error = transport.send(&chat("testMessage")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    // `/testMessage.+400: "testDescription"/`.
    let message = error.message();
    let at = message.find("testMessage").expect("testMessage");
    assert!(
        message[at + "testMessage".len() + 1..].contains("400: \"testDescription\""),
        "{error}"
    );
}

/// A client that wants `testMessage` for the receiver.
fn receiver_client(receiver: &'static str) -> SharedHttpClient {
    callback_client(move |_method, _url, options| {
        let Value::Array(body) = json_body(options) else {
            panic!("no JSON object");
        };
        assert_same_array(
            PhpArray::from_iter([
                ("to", Value::from(receiver)),
                (
                    "messages",
                    Value::Array(PhpArray::list([Value::Array(PhpArray::from_iter([
                        ("type", Value::from("text")),
                        ("text", Value::from("testMessage")),
                    ]))])),
                ),
            ]),
            body,
        );

        Returned::Response(json_response(&Value::Array(PhpArray::new()), 200))
    })
}

#[test]
fn testSendUsesTheReceiverFromTheDsn() {
    create_transport(Some(receiver_client("testReceiver")))
        .send(&chat("testMessage"))
        .unwrap();
}

#[test]
fn testSendUsesTheRecipientFromTheOptions() {
    create_transport(Some(receiver_client("customReceiver")))
        .send(&chat_with(
            "testMessage",
            options(LineBotOptions::default().to("customReceiver")),
        ))
        .unwrap();
}

#[test]
fn testSendWithForeignOptionsThrows() {
    let foreign = TestOptions::default();
    let class = foreign.class();

    let error = create_transport(None)
        .send(&chat_with("testMessage", options(foreign)))
        .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\UnsupportedOptionsException"));
    assert_eq!(
        format!(
            "The \"{}\" transport only supports instances of \"{}\" for options (instance of \"{class}\" given).",
            LineBotTransport::CLASS,
            LineBotOptions::CLASS
        ),
        error.message()
    );
}
