//! Upstream: symfony/click-send-notifier Tests/ClickSendTransportTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_click_send_notifier::{ClickSendOptions, ClickSendTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, assert_transport_exception, callback_client, get, json_body, mock_client,
    mock_response, recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport_with(
    client: Option<SharedHttpClient>,
    from: Option<&str>,
    source: Option<&str>,
    list_id: Option<&str>,
    from_email: Option<&str>,
) -> ClickSendTransport {
    ClickSendTransport::new(
        "test_username",
        "test_key",
        from,
        source,
        list_id,
        from_email,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn create_transport(client: Option<SharedHttpClient>, from: &str) -> ClickSendTransport {
    create_transport_with(
        client,
        Some(from),
        Some("test_source"),
        Some("99"),
        Some("foo@bar.com"),
    )
}

fn transport() -> ClickSendTransport {
    create_transport(None, "test_from")
}

/// `reset($body['messages'])`.
fn first_message(options: &PhpArray) -> PhpArray {
    match json_body(options) {
        Value::Array(body) => match body.get(&Key::from("messages")) {
            Some(Value::Array(messages)) => match messages.values().next() {
                Some(Value::Array(message)) => message.clone(),
                _ => panic!("no message"),
            },
            _ => panic!("no messages"),
        },
        _ => panic!("the body is not an array"),
    }
}

#[rstest]
#[case::no_zero_at_start_if_phone_number("+0")]
#[case::phone_number_too_short("+1")]
fn testInvalidArgumentExceptionIsThrownIfFromIsInvalid(#[case] from: &str) {
    let transport = create_transport(None, from);
    let error = transport.send(&sms("+33612345678", "Hello!")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException"));
    assert_eq!(
        format!(
            "The \"From\" number \"{from}\" is not a valid phone number, shortcode, or alphanumeric sender ID."
        ),
        error.message()
    );
}

#[rstest]
#[case::d0("abc")]
#[case::d1("abcd")]
#[case::d2("abcde")]
#[case::d3("abcdef")]
#[case::d4("abcdefg")]
#[case::d5("abcdefgh")]
#[case::d6("abcdefghi")]
#[case::d7("abcdefghij")]
#[case::d8("abcdefghijk")]
#[case::d9("abcdef ghij")]
#[case::d10(" abcdefghij")]
#[case::d11("abcdefghij ")]
#[case::d12("+11")]
#[case::d13("+112")]
#[case::d14("+1123")]
#[case::d15("+11234")]
#[case::d16("+112345")]
#[case::d17("+1123456")]
#[case::d18("+11234567")]
#[case::d19("+112345678")]
#[case::d20("+1123456789")]
#[case::d21("+11234567891")]
#[case::d22("+112345678912")]
#[case::d23("+1123456789123")]
#[case::d24("+11234567891234")]
#[case::d25("+112345678912345")]
fn testNoInvalidArgumentExceptionIsThrownIfFromIsValid(#[case] from: &str) {
    let message = sms("+33612345678", "Hello!");
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://rest.clicksend.com/v3/sms/send", url);
        let message = first_message(options);
        assert!(message.get(&Key::from("from_email")).is_some());
        assert!(message.get(&Key::from("list_id")).is_some());
        assert!(message.get(&Key::from("to")).is_none());
        Returned::Response(mock_response("", 200))
    });
    let transport = create_transport(Some(client), from);
    transport.send(&message).unwrap();
}

#[test]
fn testNoInvalidArgumentExceptionIsThrownIfFromIsValidWithoutOptionalParameters() {
    let message = sms("+33612345678", "Hello!");
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://rest.clicksend.com/v3/sms/send", url);
        let message = first_message(options);
        assert!(message.get(&Key::from("list_id")).is_none());
        assert!(message.get(&Key::from("to")).is_some());
        Returned::Response(mock_response("", 200))
    });
    let transport = create_transport_with(Some(client), None, None, None, None);
    transport.send(&message).unwrap();
}

#[rstest]
#[case::d0(
    "clicksend://rest.clicksend.com?from=test_from&source=test_source&list_id=99&from_email=foo%40bar.com",
    transport()
)]
fn testToString(#[case] expected: &str, #[case] transport: ClickSendTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"))]
#[case::d1(sms_with(
    "0611223344",
    "Hello!",
    "from",
    Some(options(ClickSendOptions::new(PhpArray::from_iter([(
        "custom_string",
        Value::from("test_custom_string")
    )]))))
))]
fn testSupportedMessages(#[case] message: SharedMessage) {
    test_case::supported_messages(&message, &transport());
}

#[rstest]
#[case::d0(chat("Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessages(#[case] message: SharedMessage) {
    test_case::unsupported_messages(&message, &transport());
}

#[rstest]
#[case::d0(chat("Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
) {
    test_case::unsupported_messages_throw(&message, &transport());
}

#[test]
fn testCanSetCustomHost() {
    test_case::can_set_custom_host(&transport());
}

#[test]
fn testCanSetCustomPort() {
    test_case::can_set_custom_port(&transport());
}

#[test]
fn testCanSetCustomHostAndPort() {
    test_case::can_set_custom_host_and_port(&transport());
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r"[]", 200));

    create_transport(Some(client), "+33612345679")
        .send(&sms("+33612345678", "0"))
        .unwrap();

    assert!(Value::from("0").identical(get(get(&requests.json("messages"), 0), "body")));
}

#[test]
fn testRejectedSmsIsNotReportedAsSent() {
    let client = responses_client(vec![mock_response(
        r#"{"response_code":"SUCCESS","data":{"messages":[{"status":"INVALID_RECIPIENT"}]}}"#,
        200,
    )]);
    let transport = create_transport_with(Some(client), Some("Alert"), None, None, None);

    assert_transport_exception(
        "INVALID_RECIPIENT",
        &transport,
        &sms("+33612345678", "Alert"),
    );
}

#[test]
fn testPartiallyAcceptedListIsNotRetried() {
    let client = responses_client(vec![mock_response(
        r#"{"data":{"messages":[{"status":"INVALID_RECIPIENT"},{"status":"SUCCESS"}]}}"#,
        200,
    )]);
    let message = sms("+33612345678", "Alert");

    let sent = create_transport(Some(client), "Alert")
        .send(&message)
        .unwrap()
        .unwrap();

    assert!(std::sync::Arc::ptr_eq(
        &message,
        sent.get_original_message()
    ));
}
