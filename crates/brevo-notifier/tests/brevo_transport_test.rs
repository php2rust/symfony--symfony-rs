//! Upstream: symfony/brevo-notifier Tests/BrevoTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_brevo_notifier::{BrevoOptions, BrevoTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, json_body, json_encode, mock_client, mock_response,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::{TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> BrevoTransport {
    let transport = BrevoTransport::new(
        "api-key",
        "0611223344",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

#[rstest]
#[case::d0("brevo://host.test?sender=0611223344", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: BrevoTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"))]
#[case::d1(sms_with(
    "0611223344",
    "Hello!",
    "",
    Some(options(BrevoOptions::new(PhpArray::from_iter([("tag", Value::from("foo"))]))))
))]
fn testSupportedMessages(#[case] message: SharedMessage) {
    test_case::supported_messages(&message, &create_transport(None));
}

#[rstest]
#[case::d0(chat("Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessages(#[case] message: SharedMessage) {
    test_case::unsupported_messages(&message, &create_transport(None));
}

#[rstest]
#[case::d0(chat("Hello!"))]
#[case::d1(dummy())]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
) {
    test_case::unsupported_messages_throw(&message, &create_transport(None));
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
fn testSendWithErrorResponseThrowsTransportException() {
    let client = callback_client(|_, _, _| {
        let body = json_encode(&Value::Array(PhpArray::from_iter([
            ("code", Value::from(400)),
            ("message", Value::from("bad request")),
        ])));
        Returned::Response(mock_response(&body, 400))
    });
    let transport = create_transport(Some(client));

    let error = transport.send(&sms("phone", "testMessage")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .contains("Unable to send the SMS: bad request")
    );
}

#[test]
fn testSendUsesTheTransactionalSmsSendEndpoint() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://host.test/v3/transactionalSMS/send", url);
        let expected = Value::Array(PhpArray::from_iter([
            ("sender", Value::from("0611223344")),
            ("recipient", Value::from("0699887766")),
            ("content", Value::from("Hello!")),
        ]));
        assert!(expected.identical(&json_body(options)));
        let body = json_encode(&Value::Array(PhpArray::from_iter([(
            "messageId",
            Value::from(1_511_882_900_176_220_i64),
        )])));
        Returned::Response(mock_response(&body, 201))
    });

    let sent_message = create_transport(Some(client))
        .send(&sms("0699887766", "Hello!"))
        .unwrap()
        .unwrap();
    assert_eq!(
        Some("1511882900176220".to_owned()),
        sent_message.get_message_id()
    );
}

#[test]
fn testMessageWithForeignOptionsIsNotSupported() {
    let message = sms_with(
        "0611223344",
        "Hello!",
        "",
        Some(options(TestOptions::default())),
    );

    assert!(!create_transport(None).supports(&*message));
}
