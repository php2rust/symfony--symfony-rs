//! Upstream: symfony/clickatell-notifier Tests/ClickatellTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_clickatell_notifier::ClickatellTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    json_encode, mock_client, mock_response, recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport_from(
    client: Option<SharedHttpClient>,
    from: Option<&str>,
) -> ClickatellTransport {
    ClickatellTransport::new(
        "authToken",
        from,
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

fn create_transport(client: Option<SharedHttpClient>) -> ClickatellTransport {
    create_transport_from(client, None)
}

#[rstest]
#[case::d0("clickatell://api.clickatell.com", create_transport(None))]
#[case::d1(
    "clickatell://api.clickatell.com?from=TEST",
    create_transport_from(None, Some("TEST"))
)]
fn testToString(#[case] expected: &str, #[case] transport: ClickatellTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("+33612345678", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: ClickatellTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: ClickatellTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: ClickatellTransport,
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
fn testExceptionIsThrownWhenNonMessageIsSend() {
    let transport = create_transport(None);
    let error = transport.send(&dummy()).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
}

#[test]
fn testExceptionIsThrownWhenHttpSendFailed() {
    let body = json_encode(&Value::Array(PhpArray::from_iter([(
        "error",
        Value::Array(PhpArray::from_iter([
            ("code", Value::from(105)),
            (
                "description",
                Value::from("Invalid Account Reference EX0000000"),
            ),
            ("documentation", Value::from("https://documentation-page")),
        ])),
    )])));
    let client = responses_client(vec![mock_response(&body, 500)]);
    let transport = create_transport(Some(client));

    let error = transport.send(&sms("+33612345678", "Hello!")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\TransportException"));
    assert!(error.message().contains(
        "Unable to send SMS with Clickatell: Error code 105 with message \"Invalid Account Reference EX0000000\" (https://documentation-page)."
    ));
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) = recording_client(|_, _, _| {
        mock_response(r#"{"data":{"message":[{"apiMessageId":"1"}]}}"#, 202)
    });

    create_transport(Some(client))
        .send(&sms("+33612345678", "0"))
        .unwrap();

    assert!(Value::from("0").identical(&requests.json("text")));
}
