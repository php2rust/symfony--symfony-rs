//! Upstream: symfony/free-mobile-notifier Tests/FreeMobileTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_free_mobile_notifier::FreeMobileTransport;
use rstest::rstest;
use symfony_http_client::MockResponse;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{Returned, callback_client, mock_client};
use symfony_notifier::test::messages::{chat, dummy, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> FreeMobileTransport {
    FreeMobileTransport::new(
        "login",
        "pass",
        "0611223344",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0(
    "freemobile://smsapi.free-mobile.fr/sendmsg?phone=0611223344",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: FreeMobileTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(sms("+33611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: FreeMobileTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0699887766", "Hello!"), create_transport(None))]
#[case::d1(chat("Hello!"), create_transport(None))]
#[case::d2(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: FreeMobileTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("0699887766", "Hello!"), create_transport(None))]
#[case::d1(chat("Hello!"), create_transport(None))]
#[case::d2(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: FreeMobileTransport,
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
fn testSmsMessageWithFrom() {
    let transport = create_transport(None);

    let error = transport
        .send(&sms_with("+33611223344", "test", "foo", None))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert!(error.message().contains("The \"Symfony\\Component\\Notifier\\Bridge\\FreeMobile\\FreeMobileTransport\" transport does not support \"from\" in \"Symfony\\Component\\Notifier\\Message\\SmsMessage\"."));
}

#[test]
fn testSendFailureDoesNotExposeCredentials() {
    // A response whose getStatusCode() throws the HTTP client's
    // TransportException.
    let client = callback_client(|_method, url, _options| {
        let error = format!("Could not resolve host for \"{url}\".");
        Returned::Response(MockResponse::new(
            "",
            PhpArray::from_iter([("error", Value::from(error))]),
        ))
    });
    let transport =
        FreeMobileTransport::new("login", "secretPassword", "0611223344", Some(client), None)
            .unwrap();

    let error = transport
        .send(&sms("0611223344", "testMessage"))
        .expect_err("The transport should have thrown.");
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretPassword"), "{e}");
        current = e.source();
    }
}
