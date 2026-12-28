//! Upstream: symfony/sweego-notifier Tests/SweegoTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_sweego_notifier::{SweegoOptions, SweegoSettings, SweegoTransport};
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{
    Returned, callback_client, json_body, json_response, mock_client,
};
use symfony_notifier::test::messages::{chat, dummy, options, sms, sms_with};
use symfony_notifier::test::{TestOptions, transport_test_case as test_case};
use symfony_notifier::transport::http_support::get;
use symfony_notifier::transport::{SharedHttpClient, TransportInterface};

/// `'REGION', 'CAMPAIGN_TYPE', $bat, 'CAMPAIGN_ID', $shortenUrls,
/// $shortenWithProtocol`.
fn settings(
    bat: Option<bool>,
    shorten_urls: Option<bool>,
    shorten_with_protocol: Option<bool>,
) -> SweegoSettings {
    SweegoSettings {
        region: "REGION".to_owned(),
        campaign_type: "CAMPAIGN_TYPE".to_owned(),
        bat,
        campaign_id: Some("CAMPAIGN_ID".to_owned()),
        shorten_urls,
        shorten_with_protocol,
    }
}

fn create_transport(client: Option<SharedHttpClient>) -> SweegoTransport {
    SweegoTransport::new(
        "apiKey",
        settings(Some(false), Some(true), Some(false)),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap()
}

/// The reply `{"swg_uids": ["123"]}`.
fn sent() -> Returned {
    Returned::Response(json_response(
        &Value::Array(PhpArray::from_iter([(
            "swg_uids",
            Value::Array(PhpArray::list(vec![Value::from("123")])),
        )])),
        200,
    ))
}

#[rstest]
#[case::d0(
    "sweego://api.sweego.io?region=REGION&campaign_type=CAMPAIGN_TYPE&bat=0&campaign_id=CAMPAIGN_ID&shorten_urls=1&shorten_with_protocol=0",
    create_transport(None)
)]
fn testToString(#[case] expected: &str, #[case] transport: SweegoTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SweegoTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SweegoTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SweegoTransport,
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
fn testSupportWithNotSmsMessage() {
    let transport = create_transport(None);
    let message = dummy();
    assert!(!transport.supports(&*message));
}

#[test]
fn testSupportWithNotSweegoOptions() {
    let transport = create_transport(None);
    let message = sms_with(
        "test",
        "test",
        "",
        Some(options(TestOptions::new(PhpArray::new()))),
    );
    assert!(!transport.supports(&*message));
}

#[test]
fn testSendWithInvalidMessageType() {
    let transport = create_transport(None);
    test_case::unsupported_messages_throw(&dummy(), &transport);
}

#[test]
fn testSendSmsMessage() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.sweego.io/send", url);

        let body = json_body(options);
        assert!(get(&body, "channel").identical(&Value::from("sms")));

        sent()
    });

    let transport = create_transport(Some(client));
    let sent_message = transport
        .send(&sms("0611223344", "Hello!"))
        .unwrap()
        .unwrap();

    assert_eq!(Some("123".to_owned()), sent_message.get_message_id());
}

#[test]
fn testSendSmsMessageWithOptions() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.sweego.io/send", url);

        let body = json_body(options);
        assert!(get(&body, "channel").identical(&Value::from("sms")));
        assert!(get(&body, "bat").is_null());
        assert!(get(&body, "shorten_urls").identical(&Value::Bool(true)));
        assert!(get(&body, "shorten_with_protocol").identical(&Value::Bool(false)));

        sent()
    });

    let transport =
        SweegoTransport::new("apiKey", settings(None, None, None), Some(client), None).unwrap();

    let options = SweegoOptions::new(PhpArray::from_iter([
        ("bat", Value::Null),
        ("shorten_urls", Value::Bool(true)),
        ("shorten_with_protocol", Value::Bool(false)),
        ("region", Value::from("RE")),
    ]));

    let sms_message = sms_with(
        "0611223344",
        "Hello!",
        "",
        Some(symfony_notifier::test::messages::options(options)),
    );
    let sent_message = transport.send(&sms_message).unwrap().unwrap();

    assert_eq!(Some("123".to_owned()), sent_message.get_message_id());
}
