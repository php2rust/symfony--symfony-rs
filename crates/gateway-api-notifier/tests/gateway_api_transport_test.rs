//! Upstream: symfony/gateway-api-notifier Tests/GatewayApiTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_gateway_api_notifier::{GatewayApiOptions, GatewayApiTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    json_encode, mock_client, mock_response, recording_client, responses_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> GatewayApiTransport {
    GatewayApiTransport::new(
        "authtoken",
        "Symfony",
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

#[rstest]
#[case::d0("gatewayapi://gatewayapi.com?from=Symfony", create_transport(None))]
fn testToString(#[case] expected: &str, #[case] transport: GatewayApiTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(sms_with("0611223344", "Hello!", "from", Some(options(GatewayApiOptions::new(PhpArray::from_iter([("from", Value::from("foo"))]))))), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: GatewayApiTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: GatewayApiTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: GatewayApiTransport,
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
fn testSend() {
    let body = json_encode(&Value::Array(PhpArray::from_iter([(
        "ids",
        Value::Array(PhpArray::list([Value::from(42)])),
    )])));
    let client = responses_client(vec![mock_response(&body, 200)]);

    let message = sms("3333333333", "Hello!");

    let transport = create_transport(Some(client));
    let sent_message = transport.send(&message).unwrap().unwrap();

    assert_eq!(Some("42".to_owned()), sent_message.get_message_id());
}

#[test]
fn testSendMessageEqualToZero() {
    let (client, requests) = recording_client(|_, _, _| mock_response(r#"{"ids":[1]}"#, 200));

    create_transport(Some(client))
        .send(&sms("+33612345678", "0"))
        .unwrap();

    assert!(Value::from("0").identical(&requests.json("message")));
}
