//! Upstream: symfony/kaz-info-teh-notifier Tests/KazInfoTehTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_kaz_info_teh_notifier::KazInfoTehTransport;
use rstest::rstest;
use symfony_http_client::{MockBody, MockResponse, Response};
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{Returned, callback_client, mock_client, responses_client};
use symfony_notifier::test::messages::{dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\TransportException";

fn create_transport(client: Option<SharedHttpClient>) -> KazInfoTehTransport {
    let transport = KazInfoTehTransport::new(
        "username",
        "password",
        "sender",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("test.host"));
    transport
}

fn create_client(status_code: i64, content: &str) -> SharedHttpClient {
    let response: Response = MockResponse::new(
        content,
        PhpArray::from_iter([("http_code", Value::from(status_code))]),
    );
    responses_client(vec![response])
}

#[rstest]
#[case::d0("kaz-info-teh://test.host?sender=sender", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: KazInfoTehTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("77000000000", "KazInfoTeh!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: KazInfoTehTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("420000000000", "KazInfoTeh!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: KazInfoTehTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(sms("420000000000", "KazInfoTeh!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: KazInfoTehTransport,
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
#[case::plain_http_by_default(None, "http://test.host/api?")]
#[case::https_when_ssl_is_enabled(Some(true), "https://test.host/api?")]
#[case::plain_http_when_ssl_is_disabled(Some(false), "http://test.host/api?")]
fn testSendUsesTheConfiguredScheme(
    #[case] ssl: Option<bool>,
    #[case] expected_endpoint: &'static str,
) {
    let client = callback_client(move |_method, url, _options| {
        assert!(url.starts_with(expected_endpoint), "{url}");

        Returned::Response(MockResponse::new(
            "<?xml version=\"1.0\" encoding=\"utf-8\" ?><acceptreport><statuscode>0</statuscode></acceptreport>",
            PhpArray::new(),
        ))
    });

    create_transport(Some(client))
        .set_ssl(ssl)
        .send(&sms("77000000000", "Hello!"))
        .unwrap();
}

#[rstest]
#[case::d0(
    200,
    r#"<?xml version="1.0" encoding="utf-8" ?><acceptreport><statuscode>1</statuscode><statusmessage>Status code is not valid</statusmessage></acceptreport>"#,
    "Unable to send the SMS: \"Status code is not valid\"."
)]
#[case::d1(
    200,
    "{\"message\": Response not in XML format}",
    "Unable to send the SMS: \"Couldn't read response\"."
)]
#[case::d2(
    200,
    r#"<?xml version="1.0" encoding="utf-8" ?><acceptreport><errorcode>1</errorcode><errormessage>Error code is not valid</errormessage></acceptreport>"#,
    "Unable to send the SMS: \"Error code is not valid\"."
)]
#[case::d3(
    500,
    r#"<?xml version="1.0" encoding="utf-8" ?><acceptreport><errorcode>1</errorcode><errormessage>Something went wrong</errormessage></acceptreport>"#,
    "Unable to send the SMS: \"Something went wrong\"."
)]
#[case::d4(500, "", "Unable to send the SMS: \"Couldn't read response\".")]
fn testThrowExceptionWhenMessageWasNotSent(
    #[case] status_code: i64,
    #[case] content: &str,
    #[case] error_message: &str,
) {
    let transport = create_transport(Some(create_client(status_code, content)));

    let error = transport
        .send(&sms("77000000000", "Hello, bug!"))
        .expect_err("The transport should have thrown.");
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    assert!(error.message().contains(error_message), "{error}");
}

fn send_failure_client(case: &str) -> SharedHttpClient {
    if case == "unreachable_server" {
        return callback_client(|_method, url, _options| {
            let error = format!("Could not resolve host for \"{url}\".");
            Returned::Response(MockResponse::new(
                "",
                PhpArray::from_iter([("error", Value::from(error))]),
            ))
        });
    }
    let status = if case == "error_body_read_failure" {
        500
    } else {
        200
    };
    let response: Response = MockResponse::new(
        MockBody::pieces([""]),
        PhpArray::from_iter([("http_code", Value::from(status))]),
    );
    responses_client(vec![response])
}

#[rstest]
#[case::unreachable_server("unreachable_server")]
#[case::error_body_read_failure("error_body_read_failure")]
#[case::success_body_read_failure("success_body_read_failure")]
fn testSendFailureDoesNotExposeCredentials(#[case] case: &str) {
    let transport = KazInfoTehTransport::new(
        "username",
        "secretPassword",
        "sender",
        Some(send_failure_client(case)),
        None,
    )
    .unwrap();
    transport.set_host(Some("test.host"));

    let error = transport
        .send(&sms("77000000000", "testMessage"))
        .expect_err("The transport should have thrown.");
    assert!(error.is_a(TRANSPORT_EXCEPTION));
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&error);
    while let Some(e) = current {
        assert!(!e.to_string().contains("secretPassword"), "{e}");
        current = e.source();
    }
}
