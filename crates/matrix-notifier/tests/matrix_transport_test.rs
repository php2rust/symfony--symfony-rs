//! Upstream: symfony/matrix-notifier Tests/MatrixTransportTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_matrix_notifier::{MatrixOptions, MatrixTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{Returned, callback_client, json_response, mock_client};
use symfony_notifier::test::messages::{chat_with, dummy, options, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

/// `createTransport($client, $ssl)`.
fn create_transport_ssl(client: Option<SharedHttpClient>, ssl: bool) -> MatrixTransport {
    MatrixTransport::new(
        "apiKey",
        ssl,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn create_transport(client: Option<SharedHttpClient>) -> MatrixTransport {
    create_transport_ssl(client, false)
}

fn matrix_options<const N: usize>(entries: [(&str, &str); N]) -> MatrixOptions {
    MatrixOptions::new(PhpArray::from_iter(
        entries.map(|(key, value)| (key, Value::from(value))),
    ))
}

#[rstest]
#[case::d0("matrix://", create_transport_ssl(None, true))]
fn testToString(#[case] expected: &str, #[case] transport: MatrixTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(chat_with("Hello!", options(MatrixOptions::new(PhpArray::from_iter([("recipient_id", Value::from("#testchannelalias:matrix.io")), ("format", Value::from("org.matrix.custom.html"))])))), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: MatrixTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: MatrixTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: MatrixTransport,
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
fn testUnsupportedRecipients() {
    let transport = create_transport(None);
    let error = transport
        .send(&chat_with(
            "Hello!",
            options(matrix_options([(
                "recipient_id",
                "+testchannelalias:matrix.io",
            )])),
        ))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
    assert!(
        error.message().contains(
            "Only recipients starting with \"!\",\"@\",\"#\" are supported (\"+\" given)."
        ),
        "{error}"
    );
}

#[test]
fn testUnsupportedMsgType() {
    let transport = create_transport(None);
    let error = transport
        .send(&chat_with(
            "Hello!",
            options(matrix_options([
                ("recipient_id", "@user:matrix.io"),
                ("msgtype", "m.anything"),
            ])),
        ))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
}

#[rstest]
#[case::d0(
    "!room:example.org",
    "http://host.test/_matrix/client/v3/rooms/%21room%3Aexample.org/send/m.room.message/"
)]
#[case::d1(
    "!room:example.org/state/m.room.power_levels#",
    "http://host.test/_matrix/client/v3/rooms/%21room%3Aexample.org%2Fstate%2Fm.room.power_levels%23/send/m.room.message/"
)]
#[case::d2(
    "!room:example.org/redact/$event:example.org/1?",
    "http://host.test/_matrix/client/v3/rooms/%21room%3Aexample.org%2Fredact%2F%24event%3Aexample.org%2F1%3F/send/m.room.message/"
)]
fn testSendPutsTheRoomIdInOnePathSegment(#[case] room_id: &str, #[case] expected_url_prefix: &str) {
    let requested_url = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&requested_url);
    let client = callback_client(move |_method, url, _options| {
        *seen.lock().unwrap() = Some(url.to_owned());

        Returned::Response(json_response(
            &Value::Array(PhpArray::from_iter([(
                "event_id",
                Value::from("$143273582443PhrSn:example.org"),
            )])),
            200,
        ))
    });
    let transport = create_transport(Some(client));
    transport.set_host(Some("host.test"));

    transport
        .send(&chat_with(
            "Hello!",
            options(matrix_options([
                ("recipient_id", room_id),
                ("format", "org.matrix.custom.html"),
            ])),
        ))
        .unwrap();

    let requested_url = requested_url.lock().unwrap().clone().unwrap();
    assert!(
        requested_url.starts_with(expected_url_prefix),
        "{requested_url}"
    );
}
