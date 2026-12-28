//! Upstream: symfony/smsapi-notifier Tests/SmsapiTransportTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_smsapi_notifier::SmsapiTransport;
use rstest::rstest;
use symfony_http_client::MockResponse;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, mock_client, mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> SmsapiTransport {
    create_transport_with(client, "", false, false)
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "upstream createTransport($client, $from, $fast, $test)"
)]
fn create_transport_with(
    client: Option<SharedHttpClient>,
    from: &str,
    fast: bool,
    test: bool,
) -> SmsapiTransport {
    let transport = SmsapiTransport::new(
        "testToken",
        from,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("test.host")).set_fast(fast);
    transport.set_test(test);
    transport
}

#[rstest]
#[case::d0("smsapi://test.host", create_transport(None))]
#[case::d1(
    "smsapi://test.host?fast=1",
    create_transport_with(None, "", true, false)
)]
#[case::d2(
    "smsapi://test.host?test=1",
    create_transport_with(None, "", false, true)
)]
#[case::d3(
    "smsapi://test.host?fast=1&test=1",
    create_transport_with(None, "", true, true)
)]
#[case::d4(
    "smsapi://test.host?from=testFrom",
    create_transport_with(None, "testFrom", false, false)
)]
#[case::d5(
    "smsapi://test.host?from=testFrom&fast=1",
    create_transport_with(None, "testFrom", true, false)
)]
#[case::d6(
    "smsapi://test.host?from=testFrom&test=1",
    create_transport_with(None, "testFrom", false, true)
)]
#[case::d7(
    "smsapi://test.host?from=testFrom&fast=1&test=1",
    create_transport_with(None, "testFrom", true, true)
)]
fn testToString(#[case] expected: &str, #[case] transport: SmsapiTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsapiTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SmsapiTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SmsapiTransport,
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
#[case::https_by_default(None, "https://test.host/sms.do")]
#[case::plain_http_when_ssl_is_disabled(Some(false), "http://test.host/sms.do")]
#[case::https_when_ssl_is_enabled(Some(true), "https://test.host/sms.do")]
fn testSendUsesTheConfiguredScheme(
    #[case] ssl: Option<bool>,
    #[case] expected_endpoint: &'static str,
) {
    let client = callback_client(move |_method, url, _options| {
        assert_eq!(expected_endpoint, url);

        Returned::Response(MockResponse::new(
            "{\"list\":[{\"id\":\"1\"}]}",
            PhpArray::new(),
        ))
    });

    create_transport(Some(client))
        .set_ssl(ssl)
        .send(&sms("0611223344", "Hello!"))
        .unwrap();
}

#[rstest]
#[case::d0(
    200,
    r#"{"error":101,"message":"Authorization failed"}"#,
    "Unable to send the SMS: \"Authorization failed\"."
)]
#[case::d1(500, "{}", "Unable to send the SMS: \"unknown error\".")]
#[case::d2(
    500,
    r#"{"error":null,"message":"Unknown"}"#,
    "Unable to send the SMS: \"Unknown\"."
)]
#[case::d3(
    500,
    r#"{"error":null,"message":null}"#,
    "Unable to send the SMS: \"unknown error\"."
)]
#[case::d4(500, "Internal error", "Could not decode body to an array.")]
#[case::d5(200, "Internal error", "Could not decode body to an array.")]
fn testThrowExceptionWhenMessageWasNotSent(
    #[case] status_code: i64,
    #[case] content: &str,
    #[case] error_message: &str,
) {
    let client = responses_client(vec![mock_response(content, status_code)]);
    let transport = create_transport(Some(client));

    let error = transport.send(&sms("0611223344", "Hello!")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(
        error.message().contains(error_message),
        "{}",
        error.message()
    );
}
