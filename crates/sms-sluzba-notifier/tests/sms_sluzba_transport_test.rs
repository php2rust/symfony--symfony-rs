//! Upstream: symfony/sms-sluzba-notifier Tests/SmsSluzbaTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_sms_sluzba_notifier::SmsSluzbaTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_http_client::{MockBody, MockHttpClient, MockResponse};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{Returned, responses_client};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

/// `createTransport($client, $from)`: upstream ignores both arguments
/// and lets the transport create its own client.
fn create_transport(_client: Option<SharedHttpClient>) -> SmsSluzbaTransport {
    SmsSluzbaTransport::new("username", "password", None, None).unwrap()
}

#[rstest]
#[case::d0("sms-sluzba://smsgateapi.sms-sluzba.cz", create_transport(None))]
#[case::d1("sms-sluzba://smsgateapi.sms-sluzba.cz", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: SmsSluzbaTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("608123456", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsSluzbaTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsSluzbaTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SmsSluzbaTransport,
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

fn failure_client(case: &str) -> SharedHttpClient {
    let http_code = |code: i64| PhpArray::from_iter([("http_code", Value::from(code))]);
    match case {
        "unreachable_server" => Arc::new(MockHttpClient::new(
            ResponseFactory::callback(|_, url, _| {
                let error = format!(
                    "Could not resolve host for \"{}\".",
                    String::from_utf8_lossy(url)
                );
                Ok(Returned::Response(MockResponse::new(
                    "",
                    PhpArray::from_iter([("error", Value::from(error))]),
                )))
            }),
            None,
        )),
        "html_error_page" => responses_client(vec![MockResponse::new(
            "<html>Bad Gateway</html>",
            http_code(502),
        )]),
        "empty_error_body" => responses_client(vec![MockResponse::new("", http_code(502))]),
        "error_body_read_failure" => responses_client(vec![MockResponse::new(
            MockBody::pieces([""]),
            http_code(502),
        )]),
        _ => responses_client(vec![MockResponse::new(
            MockBody::pieces([""]),
            http_code(200),
        )]),
    }
}

#[rstest]
#[case::unreachable_server("unreachable_server")]
#[case::html_error_page("html_error_page")]
#[case::empty_error_body("empty_error_body")]
#[case::error_body_read_failure("error_body_read_failure")]
#[case::success_body_read_failure("success_body_read_failure")]
fn testSendFailureDoesNotExposeCredentials(#[case] case: &str) {
    let transport = SmsSluzbaTransport::new(
        "username",
        "secretPassword",
        Some(failure_client(case)),
        None,
    )
    .unwrap();

    let error = transport
        .send(&sms("608123456", "testMessage"))
        .expect_err("The transport should have thrown.");
    assert!(
        error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"),
        "{}: {}",
        error.class_name(),
        error.message()
    );
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretPassword"), "{e}");
        current = e.source();
    }
}
