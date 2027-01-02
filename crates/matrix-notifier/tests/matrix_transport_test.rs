//! Upstream: symfony/matrix-notifier Tests/MatrixTransportTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_matrix_notifier::{MatrixOptions, MatrixTransport};
use rstest::rstest;
use symfony_http_client::MockResponse;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, assert_transport_exception, at, callback_client, json_response, mock_client,
    mock_response, recording_client, responses_client, text,
};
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

/// A client for one answer, on `host.test`.
fn transport_with(client: SharedHttpClient) -> MatrixTransport {
    let transport = create_transport(Some(client));
    transport.set_host(Some("host.test"));
    transport
}

/// `new ChatMessage('Hello!', new MatrixOptions(['recipient_id' => $id]))`.
fn hello(recipient_id: &str) -> SharedMessage {
    chat_with(
        "Hello!",
        options(matrix_options([("recipient_id", recipient_id)])),
    )
}

#[test]
fn testSendCreatesTheFirstDirectMessageRoom() {
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&bodies);
    let (client, requests) = recording_client(move |method, url, options| {
        seen.lock().unwrap().push(text(at(options, "body")));
        if url.ends_with("/account/whoami") {
            mock_response(r#"{"user_id":"@bot:example.org"}"#, 200)
        } else if "GET" == method {
            mock_response(
                r#"{"errcode":"M_NOT_FOUND","error":"Account data not found."}"#,
                404,
            )
        } else if url.ends_with("/createRoom") {
            mock_response(r#"{"room_id":"!new:example.org"}"#, 200)
        } else if url.ends_with("/account_data/m.direct") {
            mock_response("[]", 200)
        } else {
            mock_response(r#"{"event_id":"$143273582443PhrSn:example.org"}"#, 200)
        }
    });

    let sent = transport_with(client)
        .send(&chat_with(
            "Hello!",
            options(matrix_options([
                ("recipient_id", "@user:example.org"),
                ("format", "org.matrix.custom.html"),
            ])),
        ))
        .unwrap()
        .unwrap();

    assert_eq!(
        Some("$143273582443PhrSn:example.org".to_owned()),
        sent.get_message_id()
    );
    let lines = requests.lines();
    let update = lines
        .iter()
        .position(|line| {
            line == "PUT http://host.test/_matrix/client/v3/user/%40bot%3Aexample.org/account_data/m.direct"
        })
        .unwrap();
    assert_eq!(
        r#"{"@user:example.org":["!new:example.org"]}"#,
        bodies.lock().unwrap()[update]
    );
    assert!(lines.last().unwrap().starts_with(
        "PUT http://host.test/_matrix/client/v3/rooms/%21new%3Aexample.org/send/m.room.message/"
    ));
}

#[test]
fn testSendWithoutFormat() {
    let (client, requests) = recording_client(|_, _, _| {
        mock_response(r#"{"event_id":"$143273582443PhrSn:example.org"}"#, 200)
    });

    transport_with(client)
        .send(&hello("!room:example.org"))
        .unwrap();

    assert_eq!(
        r#"{"recipient_id":"!room:example.org","msgtype":"m.text","body":"Hello!"}"#,
        requests.body()
    );
}

#[test]
fn testSendWhenTheServerCannotBeReached() {
    let client = responses_client(vec![MockResponse::new(
        "",
        PhpArray::from_iter([("error", Value::from("Connection refused"))]),
    )]);

    assert_transport_exception(
        "Could not reach the Matrix server.",
        &transport_with(client),
        &hello("!room:example.org"),
    );
}

#[rstest]
#[case::forbidden(
    403,
    r#"{"errcode":"M_FORBIDDEN","error":"You are not invited to this room."}"#,
    "You are not invited to this room. (M_FORBIDDEN)"
)]
#[case::expired_token(
    401,
    r#"{"errcode":"M_UNKNOWN_TOKEN","error":"Invalid access token passed."}"#,
    "Invalid access token passed. (M_UNKNOWN_TOKEN)"
)]
#[case::unknown_room(
    404,
    r#"{"errcode":"M_NOT_FOUND","error":"Unknown room"}"#,
    "Unknown room (M_NOT_FOUND)"
)]
#[case::rate_limit(
    429,
    r#"{"errcode":"M_LIMIT_EXCEEDED","error":"Too Many Requests","retry_after_ms":2000}"#,
    "Too Many Requests (M_LIMIT_EXCEEDED)"
)]
#[case::server_error(
    500,
    r#"{"errcode":"M_UNKNOWN","error":"Internal server error"}"#,
    "Internal server error (M_UNKNOWN)"
)]
#[case::no_error_message(500, r#"{"errcode":"M_UNKNOWN"}"#, "unknown error (M_UNKNOWN)")]
#[case::proxy_error(502, "<html><body>Bad Gateway</body></html>", "unknown error (502)")]
fn testSendWithErrorResponseThrows(
    #[case] http_code: i64,
    #[case] body: &str,
    #[case] expected: &str,
) {
    let client = responses_client(vec![mock_response(body, http_code)]);

    assert_transport_exception(
        &format!("Error: Matrix responded with \"{expected}\""),
        &transport_with(client),
        &hello("!room:example.org"),
    );
}

#[test]
fn testSendToAnUnknownAliasThrows() {
    let client = responses_client(vec![mock_response(
        r#"{"errcode":"M_NOT_FOUND","error":"Room alias not found."}"#,
        404,
    )]);

    assert_transport_exception(
        "Error: Matrix responded with \"Room alias not found. (M_NOT_FOUND)\"",
        &transport_with(client),
        &hello("#room:example.org"),
    );
}

#[test]
fn testNoRoomIsCreatedWhenTheDirectChatsCannotBeRead() {
    let (client, requests) = recording_client(|_, url, _| {
        if url.ends_with("/account/whoami") {
            mock_response(r#"{"user_id":"@bot:example.org"}"#, 200)
        } else {
            mock_response(
                r#"{"errcode":"M_LIMIT_EXCEEDED","error":"Too Many Requests"}"#,
                429,
            )
        }
    });

    assert_transport_exception(
        "Error: Matrix responded with \"Too Many Requests (M_LIMIT_EXCEEDED)\"",
        &transport_with(client),
        &hello("@user:example.org"),
    );

    assert_eq!(2, requests.count());
}
