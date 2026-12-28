//! Upstream: symfony/spot-hit-notifier Tests/SpotHitTransportTest.php

use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_spot_hit_notifier::SpotHitTransport;
use rstest::rstest;
use symfony_notifier::message::SharedMessage;
use symfony_notifier::test::http::{Returned, callback_client, json_response, mock_client};
use symfony_notifier::test::messages::{chat, dummy, sms};
use symfony_notifier::test::transport_test_case as test_case;
use symfony_notifier::transport::http_support::{at, text};
use symfony_notifier::transport::{ConfigurableTransport, SharedHttpClient, TransportInterface};

fn create_transport(client: Option<SharedHttpClient>) -> SpotHitTransport {
    let transport = SpotHitTransport::new(
        "api_token",
        Some("MyCompany"),
        Some(client.unwrap_or_else(mock_client)),
        None,
    )
    .unwrap();
    transport.set_host(Some("host.test"));
    transport
}

/// `createTransport()` after `$setup($transport)`.
fn create_transport_with(setup: impl FnOnce(&SpotHitTransport)) -> SpotHitTransport {
    let transport = create_transport(None);
    setup(&transport);
    transport
}

/// The reply `{"resultat": {"success": "true"}, "id": "???"}`.
fn success() -> Returned {
    Returned::Response(json_response(
        &Value::Array(PhpArray::from_iter([
            (
                "resultat",
                Value::Array(PhpArray::from_iter([("success", Value::from("true"))])),
            ),
            ("id", Value::from("???")),
        ])),
        200,
    ))
}

#[rstest]
#[case::d0("spothit://host.test?from=MyCompany", create_transport(None))]
#[case::d1("spothit://host.test?from=MyCompany&smslong=1", create_transport_with(|t| { t.set_sms_long(Some(true)); }))]
#[case::d2("spothit://host.test?from=MyCompany&smslongnbr=3", create_transport_with(|t| { t.set_long_nbr(Some(3)); }))]
#[case::d3("spothit://host.test?from=MyCompany&smslong=1&smslongnbr=3", create_transport_with(|t| { t.set_sms_long(Some(true)).set_long_nbr(Some(3)); }))]
fn testToString(#[case] expected: &str, #[case] transport: SpotHitTransport) {
    test_case::to_string(expected, &transport);
}

#[rstest]
#[case::d0(sms("0611223344", "Hello!"), create_transport(None))]
#[case::d1(sms("+33611223344", "Hello!"), create_transport(None))]
fn testSupportedMessages(#[case] message: SharedMessage, #[case] transport: SpotHitTransport) {
    test_case::supported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessages(#[case] message: SharedMessage, #[case] transport: SpotHitTransport) {
    test_case::unsupported_messages(&message, &transport);
}

#[rstest]
#[case::d0(chat("Hello!"), create_transport(None))]
#[case::d1(dummy(), create_transport(None))]
fn testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend(
    #[case] message: SharedMessage,
    #[case] transport: SpotHitTransport,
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
fn testShouldSendAMessageUsingTheSpotHitAPI() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://www.spot-hit.fr/api/envoyer/sms", url);
        assert_eq!(
            "key=&destinataires=0611223344&type=premium&message=Hello%21&expediteur=",
            text(at(options, "body"))
        );

        success()
    });
    let transport = SpotHitTransport::new("", Some(""), Some(client), None).unwrap();
    transport.send(&sms("0611223344", "Hello!")).unwrap();
}

/// `$assertions($bodyArguments)` of `argumentsProvider`.
type Assertions = fn(&PhpArray);

#[rstest]
#[case::d0(
    |t: &SpotHitTransport| { t.set_sms_long(Some(true)); },
    (|body| assert_eq!("1", text(at(body, "smslong")))) as Assertions
)]
#[case::d1(
    |t: &SpotHitTransport| { t.set_long_nbr(Some(3)); },
    (|body| assert_eq!("3", text(at(body, "smslongnbr")))) as Assertions
)]
#[case::d2(
    |t: &SpotHitTransport| { t.set_sms_long(Some(true)); t.set_long_nbr(Some(3)); },
    (|body| {
        assert_eq!("1", text(at(body, "smslong")));
        assert_eq!("3", text(at(body, "smslongnbr")));
    }) as Assertions
)]
fn testShouldForwardArgumentToRequest(
    #[case] setup_transport: fn(&SpotHitTransport),
    #[case] assertions: Assertions,
) {
    let client = callback_client(move |_method, _url, options| {
        let body_fields = parse_str(text(at(options, "body")).as_bytes());
        assertions(&body_fields);

        success()
    });
    let transport = SpotHitTransport::new("", Some(""), Some(client), None).unwrap();
    setup_transport(&transport);
    transport.send(&sms("0611223344", "Hello!")).unwrap();
}
