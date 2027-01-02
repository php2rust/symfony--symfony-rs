//! Upstream: symfony/smsbox-notifier Tests/Webhook/SmsboxRequestParserTest.php

use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_smsbox_notifier::webhook::SmsboxRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_remote_event::Event;
use symfony_remote_event::event::SmsEvent;
use symfony_webhook::ExceptionClass;
use symfony_webhook::client::{Parsed, RequestParserInterface};

/// `Fixtures/delivred.txt`.
const DELIVRED: &str = include_str!("fixtures/delivred.txt");

/// `Request::create('/', 'GET', $parameters, [], [], ['REMOTE_ADDR' =>
/// $ip])`, with `parse_str(trim($payload), $parameters)`.
fn request(payload: &str, ip: &str) -> Request {
    Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("GET")),
            parameters: parse_str(payload.trim().as_bytes()),
            server: PhpArray::from_iter([("REMOTE_ADDR", Value::from(ip))]),
            ..Create::default()
        },
    )
    .unwrap()
}

/// `createRequest($payload)`.
fn create_request(payload: &str) -> Request {
    request(payload, "37.59.198.135")
}

/// `Fixtures/delivred.php`: the expected event.
fn delivred() -> SmsEvent {
    let payload = parse_str(DELIVRED.trim().as_bytes());
    let mut wh = SmsEvent::new(SmsEvent::DELIVERED, "250207960297", payload);
    wh.set_recipient_phone("33612346578");
    wh
}

/// `AbstractRequestParserTestCase::testParse()`, one case per fixture.
#[rstest]
#[case::delivred(DELIVRED, delivred())]
fn testParse(#[case] payload: &str, #[case] expected: SmsEvent) {
    let mut request = create_request(payload);
    let parser = SmsboxRequestParser::default();

    let wh = parser.parse(&mut request, "").unwrap();

    let Some(Parsed::Event(wh)) = wh else {
        panic!("an event: {wh:?}");
    };
    let expected_phone = expected.get_recipient_phone().to_owned();
    let expected = Event::Sms(expected);
    assert_eq!(expected.class(), wh.class());
    assert_eq!(expected.get_name(), wh.get_name());
    assert_eq!(expected.get_id(), wh.get_id());
    assert!(
        Value::Array(expected.get_payload().clone())
            .identical(&Value::Array(wh.get_payload().clone()))
    );
    let Event::Sms(wh) = wh else {
        panic!("an SmsEvent");
    };
    assert_eq!(expected_phone, wh.get_recipient_phone());
}

#[test]
fn testProviderIpsExposed() {
    assert!(SmsboxRequestParser::PROVIDER_IPS.contains(&"37.59.198.135"));
    assert!(!SmsboxRequestParser::PROVIDER_IPS.contains(&"127.0.0.1"));
}

#[test]
fn testDefaultRejectsUnknownIp() {
    let mut request = request(DELIVRED, "198.51.100.7");

    let error = SmsboxRequestParser::default()
        .parse(&mut request, "")
        .expect_err("a RejectWebhookException");
    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
}

#[test]
fn testAllowedIpsConstructorOverride() {
    let mut request = request(DELIVRED, "198.51.100.7");

    let parser = SmsboxRequestParser::new(["198.51.100.7"]);
    assert!(parser.parse(&mut request, "").unwrap().is_some());
}

#[rstest]
#[case::minus_1("-1")]
#[case::d9("9")]
#[case::d10("10")]
fn testStatusesWithoutEventAreIgnored(#[case] status: &str) {
    let mut request = create_request(&format!(
        "numero=33612346578&reference=250207960297&accuse={status}&ts=1737368770"
    ));

    assert!(
        SmsboxRequestParser::default()
            .parse(&mut request, "")
            .unwrap()
            .is_none()
    );
}

#[test]
fn testSuccessfulResponseIsA200() {
    let parser = SmsboxRequestParser::default();
    let response = RequestParserInterface::create_successful_response(&parser, None).unwrap();

    assert_eq!(200, response.get_status_code());
    assert_eq!(
        Some(PhpString::from("OK")),
        response.get_content().map(|content| content.clone())
    );
}
