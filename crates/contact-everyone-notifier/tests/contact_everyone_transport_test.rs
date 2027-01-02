//! Upstream: symfony/contact-everyone-notifier Tests/ContactEveryoneTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_contact_everyone_notifier::{ContactEveryoneOptions, ContactEveryoneTransport};
use rstest::rstest;
use symfony_http_client::MockBody;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, at, callback_client, get, mock_client, mock_response, recording_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> ContactEveryoneTransport {
    ContactEveryoneTransport::new(
        "API_TOKEN",
        Some("Symfony"),
        Some("Foo"),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0(
    "contact-everyone://contact-everyone.orange-business.com?diffusionname=Symfony&category=Foo",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: ContactEveryoneTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(sms_with("0611223344", "Hello!", "from", Some(options(ContactEveryoneOptions::new(PhpArray::from_iter([("from", Value::from("foo"))]))))), create_transport(None))]
fn testSupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: ContactEveryoneTransport,
) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(
    #[case] message: SharedMessage,
    #[case] transport: ContactEveryoneTransport,
) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: ContactEveryoneTransport,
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
fn testSendSuccessfully() {
    let message_id = "0123456789abcd";
    let client = callback_client(move |_, _, _| Returned::Response(mock_response(message_id, 200)));
    let transport = create_transport(Some(client));

    let sent_message = transport
        .send(&sms("phone", "testMessage"))
        .unwrap()
        .unwrap();
    assert_eq!(Some(message_id.to_owned()), sent_message.get_message_id());
}

#[test]
fn testSmsMessageWithFrom() {
    let transport = create_transport(None);
    let error = transport
        .send(&sms_with("0600000000", "test", "foo", None))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "The \"Symfony\\Component\\Notifier\\Bridge\\ContactEveryone\\ContactEveryoneTransport\" transport does not support \"from\" in \"Symfony\\Component\\Notifier\\Message\\SmsMessage\".",
        error.message()
    );
}

fn info(entries: &[(&str, Value)]) -> PhpArray {
    PhpArray::from_iter(entries.iter().cloned())
}

fn failure_client(case: &str) -> SharedHttpClient {
    let response = |body: MockBody, http_code: i64| {
        symfony_http_client::MockResponse::new(body, info(&[("http_code", Value::from(http_code))]))
    };
    match case {
        "unreachable_server" => std::sync::Arc::new(symfony_http_client::MockHttpClient::new(
            ResponseFactory::callback(|_, url, _| {
                let error = format!(
                    "Could not resolve host for \"{}\".",
                    String::from_utf8_lossy(url)
                );
                Ok(Returned::Response(symfony_http_client::MockResponse::new(
                    "",
                    info(&[("error", Value::from(error))]),
                )))
            }),
            None,
        )),
        "html_error_page" => symfony_notifier::test::http::responses_client(vec![response(
            "<html>Bad Gateway</html>".into(),
            502,
        )]),
        "empty_error_body" => {
            symfony_notifier::test::http::responses_client(vec![response("".into(), 502)])
        }
        "error_body_read_failure" => {
            symfony_notifier::test::http::responses_client(vec![response(
                MockBody::pieces([""]),
                502,
            )])
        }
        _ => symfony_notifier::test::http::responses_client(vec![response(
            MockBody::pieces([""]),
            200,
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
    let transport = ContactEveryoneTransport::new(
        "secretToken",
        Some("Symfony"),
        Some("Foo"),
        Some(failure_client(case)),
        None,
    )
    .unwrap();

    let error = transport
        .send(&sms("0611223344", "testMessage"))
        .expect_err("The transport should have thrown.");
    assert!(
        error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"),
        "{}: {}",
        error.class_name(),
        error.message()
    );
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretToken"), "{e}");
        current = e.source();
    }
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r"[]", 200));

    create_transport(Some(client))
        .send(&sms("+33612345678", "0"))
        .unwrap();

    assert!(Value::from("0").identical(get(at(&requests.options(), "query"), "msg")));
}
