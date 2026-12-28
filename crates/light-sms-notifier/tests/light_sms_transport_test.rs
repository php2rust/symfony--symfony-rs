//! Upstream: symfony/light-sms-notifier Tests/LightSmsTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_light_sms_notifier::LightSmsTransport;
use rstest::rstest;
use symfony_http_client::{MockBody, MockResponse, Response};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{Returned, callback_client, mock_client, responses_client};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\TransportException";

fn create_transport(client: Option<SharedHttpClient>) -> LightSmsTransport {
    LightSmsTransport::new(
        "accountSid",
        "authToken",
        "from",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("lightsms://www.lightsms.com?from=from", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: LightSmsTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: LightSmsTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: LightSmsTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: LightSmsTransport,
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

#[rstest]
#[case::empty_object("{}")]
#[case::another_phone_number(r#"{"611223344":{"error":"0","id_sms":"42"}}"#)]
fn testSendFailsWhenTheResponseHasNoErrorCode(#[case] body: &str) {
    let response: Response = MockResponse::new(body, PhpArray::new());
    let transport = create_transport(Some(responses_client(vec![response])));

    let error = transport
        .send(&sms("0611223344", "Hello!"))
        .expect_err("The transport should have thrown.");
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(
        error.message().contains("Unable to send the SMS."),
        "{error}"
    );
}

fn send_failure_client(case: &str) -> SharedHttpClient {
    let response: Response = match case {
        "unreachable_server" => {
            return callback_client(|_method, url, _options| {
                let error = format!("Could not resolve host for \"{url}\".");
                Returned::Response(MockResponse::new(
                    "",
                    PhpArray::from_iter([("error", Value::from(error))]),
                ))
            });
        }
        "html_success_page" => MockResponse::new(
            "<html>OK</html>",
            PhpArray::from_iter([("http_code", Value::from(200))]),
        ),
        "empty_success_body" => {
            MockResponse::new("", PhpArray::from_iter([("http_code", Value::from(200))]))
        }
        _ => MockResponse::new(
            MockBody::pieces([""]),
            PhpArray::from_iter([("http_code", Value::from(200))]),
        ),
    };
    responses_client(vec![response])
}

#[rstest]
#[case::unreachable_server("unreachable_server")]
#[case::html_success_page("html_success_page")]
#[case::empty_success_body("empty_success_body")]
#[case::success_body_read_failure("success_body_read_failure")]
fn testSendFailureDoesNotExposeCredentials(#[case] case: &str) {
    let transport = LightSmsTransport::new(
        "secretLogin",
        "secretPassword",
        "from",
        Some(send_failure_client(case)),
        None,
    )
    .unwrap();

    let error = transport
        .send(&sms("0611223344", "testMessage"))
        .expect_err("The transport should have thrown.");
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretLogin"), "{e}");
        assert!(!e.to_string().contains("signature"), "{e}");
        current = e.source();
    }
}
