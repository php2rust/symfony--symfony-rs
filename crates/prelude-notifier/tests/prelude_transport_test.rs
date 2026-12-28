//! Upstream: symfony/prelude-notifier Tests/PreludeTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_prelude_notifier::{PreludeOptions, PreludeTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, header_lines, json_body, json_encode, json_response, mock_client,
    mock_response, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> PreludeTransport {
    let transport = PreludeTransport::new(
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
#[case::d0("prelude://host.test?sender=0611223344", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: PreludeTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: PreludeTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: PreludeTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: PreludeTransport,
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

/// Upstream mocks a `ResponseInterface` (status 400, a JSON body); a
/// `MockResponse` with the same status and body stands in for it.
#[test]
fn testSendWithErrorResponseThrowsTransportException() {
    let body = json_encode(&Value::Array(PhpArray::from_iter([
        ("code", Value::Int(400)),
        ("message", Value::from("bad request")),
    ])));
    let client = responses_client(vec![mock_response(&body, 400)]);

    let transport = create_transport(Some(client));

    let error = transport
        .send(&sms_with(
            "phone",
            "testMessage",
            "",
            Some(options(PreludeOptions::default().template_id("tpl_123"))),
        ))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .contains("Unable to send the SMS: bad request")
    );
}

#[test]
fn testSendWithoutTemplateIdThrowsLogicException() {
    let transport = create_transport(None);

    let error = transport.send(&sms("phone", "testMessage")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
    assert!(
        error
            .message()
            .contains("The \"template_id\" option is required")
    );
}

#[test]
fn testSendWithOptions() {
    let expected_body = Value::Array(PhpArray::from_iter([
        ("to", Value::from("+33612345678")),
        ("from", Value::from("0611223344")),
        ("template_id", Value::from("tpl_123")),
        (
            "variables",
            Value::Array(PhpArray::from_iter([("order_id", Value::from("12345"))])),
        ),
        ("locale", Value::from("fr-FR")),
    ]));

    let client = callback_client(move |method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://host.test/v2/notify", url);
        assert!(
            header_lines(options)
                .iter()
                .any(|header| header == "Authorization: Bearer api-key")
        );
        // `assertEqualsCanonicalizing()`: the same entries, in any order.
        let sent = json_body(options);
        assert!(
            php2rs_compatibility_tools::value::compare::loose_equals(&expected_body, &sent),
            "{expected_body:?} != {sent:?}"
        );

        Returned::Response(json_response(
            &Value::Array(PhpArray::from_iter([("id", Value::from("msg_abc123"))])),
            200,
        ))
    });

    let sent_message = create_transport(Some(client))
        .send(&sms_with(
            "+33612345678",
            "testMessage",
            "",
            Some(options(
                PreludeOptions::default()
                    .template_id("tpl_123")
                    .variables(PhpArray::from_iter([("order_id", Value::from("12345"))]))
                    .locale("fr-FR"),
            )),
        ))
        .unwrap()
        .unwrap();

    assert_eq!(Some("msg_abc123".to_owned()), sent_message.get_message_id());
    assert_eq!(
        "prelude://host.test?sender=0611223344",
        sent_message.get_transport()
    );
}
