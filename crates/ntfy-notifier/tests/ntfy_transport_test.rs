//! Upstream: symfony/ntfy-notifier Tests/NtfyTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_ntfy_notifier::NtfyTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, header_lines, json_body, json_response, mock_client,
};
use symfony_notifier::test::messages::{dummy, push, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> NtfyTransport {
    NtfyTransport::new("test", true, Some(client.unwrap_or_else(mock_client)), None).unwrap()
}

#[rstest]
#[case::d0("ntfy://ntfy.sh/test", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: NtfyTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(push("Hello!", "Symfony Notifier", None), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: NtfyTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0123456789", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: NtfyTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0123456789", "Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: NtfyTransport,
) {
    test_case::unsupported_messages_throw(&message, &transport);
}

#[test]
fn testCanSetCustomHost() {
    let transport = create_transport(None);
    let custom_host = test_case::CUSTOM_HOST;
    transport.set_host(Some(custom_host));
    assert_eq!(format!("ntfy://{custom_host}/test"), transport.to_string());
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&create_transport(None));
}

#[test]
fn testCanSetCustomHostAndPort() {
    let transport = create_transport(None);
    let custom_host = test_case::CUSTOM_HOST;
    let custom_port = test_case::CUSTOM_PORT;
    transport.set_host(Some(custom_host));
    transport.set_port(Some(custom_port));
    assert_eq!(
        format!("ntfy://{custom_host}:{custom_port}/test"),
        transport.to_string()
    );
}

/// A client that checks the sent body (and the `Authorization` header
/// when one is expected) and answers with a message id.
fn checking_client(expected_authorization: Option<&'static str>) -> SharedHttpClient {
    callback_client(move |_method, _url, options| {
        let expected_body = Value::Array(PhpArray::from_iter([
            ("topic", Value::from("test")),
            ("title", Value::from("Hello")),
            ("message", Value::from("World")),
        ]));
        // `assertJsonStringEqualsJsonString()`.
        let sent = json_body(options);
        assert!(
            php2rs_compatibility_tools::value::compare::loose_equals(&expected_body, &sent),
            "{expected_body:?} != {sent:?}"
        );
        if let Some(expected_authorization) = expected_authorization {
            assert!(
                header_lines(options)
                    .iter()
                    .any(|header| header == expected_authorization)
            );
        }

        Returned::Response(json_response(
            &Value::Array(PhpArray::from_iter([
                ("id", Value::from("2BYIwRmvBKcv")),
                ("event", Value::from("message")),
            ])),
            200,
        ))
    })
}

#[test]
fn testSend() {
    let transport = create_transport(Some(checking_client(None)));

    let sent_message = transport
        .send(&push("Hello", "World", None))
        .unwrap()
        .unwrap();

    assert_eq!(
        Some("2BYIwRmvBKcv".to_owned()),
        sent_message.get_message_id()
    );
}

/// A client that wants the plain HTTP endpoint.
fn plain_http_client() -> SharedHttpClient {
    callback_client(|_method, url, _options| {
        assert!(url.starts_with("http://ntfy.sh"), "{url}");

        Returned::Response(json_response(
            &Value::Array(PhpArray::from_iter([
                ("id", Value::from("2BYIwRmvBKcv")),
                ("event", Value::from("message")),
            ])),
            200,
        ))
    })
}

#[test]
fn testSendUsesPlainHttpWhenSslIsDisabled() {
    NtfyTransport::new("test", false, Some(plain_http_client()), None)
        .unwrap()
        .send(&push("Hello", "World", None))
        .unwrap();

    create_transport(Some(plain_http_client()))
        .set_ssl(Some(false))
        .send(&push("Hello", "World", None))
        .unwrap();
}

#[test]
fn testSendWithPassword() {
    let transport = create_transport(Some(checking_client(Some(
        "Authorization: Bearer testtokentesttoken",
    ))))
    .set_password(Some("testtokentesttoken"));

    let sent_message = transport
        .send(&push("Hello", "World", None))
        .unwrap()
        .unwrap();

    assert_eq!(
        Some("2BYIwRmvBKcv".to_owned()),
        sent_message.get_message_id()
    );
}

#[test]
fn testSendWithUserAndPassword() {
    let transport = create_transport(Some(checking_client(Some(
        "Authorization: Basic dGVzdF91c2VyOnRlc3RfcGFzc3dvcmQ=",
    ))))
    .set_user(Some("test_user"))
    .set_password(Some("test_password"));

    let sent_message = transport
        .send(&push("Hello", "World", None))
        .unwrap()
        .unwrap();

    assert_eq!(
        Some("2BYIwRmvBKcv".to_owned()),
        sent_message.get_message_id()
    );
}
