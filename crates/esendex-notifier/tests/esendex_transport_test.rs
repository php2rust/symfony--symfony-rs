//! Upstream: symfony/esendex-notifier Tests/EsendexTransportTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_esendex_notifier::{EsendexOptions, EsendexTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, json_body, json_encode, mock_client, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\TransportException";
const MESSAGE_ID: &str = "5f0c2a91d3e47b";

fn batch_body(id: &str) -> String {
    let header = Value::Array(PhpArray::from_iter([("id", Value::from(id))]));
    let headers = Value::Array(PhpArray::list([header]));
    let batch = Value::Array(PhpArray::from_iter([("messageheaders", headers)]));
    json_encode(&Value::Array(PhpArray::from_iter([("batch", batch)])))
}

fn create_transport(client: Option<SharedHttpClient>) -> EsendexTransport {
    let transport = EsendexTransport::new(
        "email",
        "password",
        "testAccountReference",
        "testFrom",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

#[rstest]
#[case::d0(
    "esendex://host.test?accountreference=testAccountReference&from=testFrom",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: EsendexTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(sms_with("0611223344", "Hello!", "from", Some(options(EsendexOptions::new(PhpArray::from_iter([("from", Value::from("foo"))]))))), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: EsendexTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: EsendexTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: EsendexTransport,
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
fn testSendWithErrorResponseThrowsTransportException() {
    let client = responses_client(vec![mock_response("", 500)]);
    let transport = create_transport(Some(client));

    let error = transport.send(&sms("phone", "testMessage")).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(
        error
            .message()
            .contains("Unable to send the SMS: error 500.")
    );
}

#[test]
fn testSendWithErrorResponseContainingDetailsThrowsTransportException() {
    let error = Value::Array(PhpArray::from_iter([
        ("code", Value::from("accountreference_invalid")),
        (
            "description",
            Value::from("Invalid Account Reference EX0000000"),
        ),
    ]));
    let body = json_encode(&Value::Array(PhpArray::from_iter([(
        "errors",
        Value::Array(PhpArray::list([error])),
    )])));
    let client = responses_client(vec![mock_response(&body, 500)]);
    let transport = create_transport(Some(client));

    let error = transport.send(&sms("phone", "testMessage")).unwrap_err();
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(error.message().contains(
        "Unable to send the SMS: error 500. Details from Esendex: accountreference_invalid: \"Invalid Account Reference EX0000000\"."
    ));
}

#[test]
fn testSendWithSuccessfulResponseDispatchesMessageEvent() {
    let client = responses_client(vec![mock_response(&batch_body(MESSAGE_ID), 200)]);
    let transport = create_transport(Some(client));

    let sent_message = transport
        .send(&sms("phone", "testMessage"))
        .unwrap()
        .unwrap();

    assert_eq!(Some(MESSAGE_ID.to_owned()), sent_message.get_message_id());
}

#[test]
fn testSentMessageContainsAnArrayOfMessages() {
    let request_options = Arc::new(Mutex::new(PhpArray::new()));
    let captured = Arc::clone(&request_options);
    let client = callback_client(move |_method, _url, options| {
        *captured.lock().unwrap() = options.clone();
        Returned::Response(mock_response(&batch_body(MESSAGE_ID), 200))
    });
    let transport = create_transport(Some(client));

    transport.send(&sms("phone", "testMessage")).unwrap();

    let body = json_body(&request_options.lock().unwrap());
    let Value::Array(body) = body else {
        panic!("a JSON object body");
    };
    let Some(Value::Array(messages)) = body.get(&"messages".into()) else {
        panic!("messages is an array");
    };
    assert_eq!(1, messages.len());
    let Some(Value::Array(first)) = messages.get(&0.into()) else {
        panic!("a message");
    };
    assert!(Value::from("phone").identical(first.get(&"to".into()).unwrap()));
    assert!(Value::from("testMessage").identical(first.get(&"body".into()).unwrap()));
}
