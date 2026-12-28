//! Upstream: symfony/twilio-notifier Tests/Webhook/TwilioRequestParserTest.php

use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64};
use php2rs_rustfony_twilio_notifier::webhook::TwilioRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_notifier::transport::http_support::text;
use symfony_remote_event::Event;
use symfony_remote_event::event::SmsEvent;
use symfony_webhook::client::{Parsed, RequestParserInterface};
use symfony_webhook::hash::hash_hmac_binary;
use symfony_webhook::test::AbstractRequestParserTestCase;
use symfony_webhook::{Error, ExceptionClass, Result};

/// `Fixtures/delivered.txt`.
const DELIVERED: &str = include_str!("fixtures/delivered.txt");

/// `Request::create($uri, 'POST', $parameters, [], [], $server, $content)`.
fn request(uri: &str, parameters: PhpArray, server: &[(&str, &str)], content: &str) -> Request {
    let mut bag = PhpArray::new();
    for (key, value) in server {
        bag.insert(*key, Value::from(*value));
    }
    Request::create_with(
        uri,
        Create {
            method: Some(PhpString::from("POST")),
            parameters,
            server: bag,
            content: content.into(),
            ..Create::default()
        },
    )
    .unwrap()
}

/// `$params` of the signature tests.
fn params() -> PhpArray {
    PhpArray::from_iter([
        ("MessageSid", Value::from("SM1234")),
        ("MessageStatus", Value::from("delivered")),
        ("To", Value::from("+15555550100")),
    ])
}

struct TwilioRequestParserTest;

impl AbstractRequestParserTestCase for TwilioRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(TwilioRequestParser)
    }

    /// The signature is the one Twilio computes for the `delivered.txt`
    /// fixture; see <https://www.twilio.com/docs/usage/webhooks/webhooks-security>.
    fn create_request(&self, payload: &str) -> Result<Request> {
        Ok(request(
            "/",
            parse_str(payload.trim().as_bytes()),
            &[
                ("Content-Type", "application/x-www-form-urlencoded"),
                ("HTTP_X-Twilio-Signature", "xllaS9aFah5h0erZk5LjbK8XC3M="),
            ],
            "",
        ))
    }

    fn get_secret(&self) -> String {
        "s3cret-token".to_owned()
    }

    fn get_fixture_extension(&self) -> &'static str {
        "txt"
    }
}

/// `Fixtures/delivered.php`: the expected event.
fn delivered() -> SmsEvent {
    let payload = parse_str(DELIVERED.trim().as_bytes());
    let mut wh = SmsEvent::new(
        SmsEvent::DELIVERED,
        "SM4262411b90e5464b98a4f66a49c57a97",
        payload,
    );
    wh.set_recipient_phone("+15622089096");
    wh
}

/// `AbstractRequestParserTestCase::testParse()`, one case per fixture.
#[rstest]
#[case::delivered(DELIVERED, delivered())]
fn testParse(#[case] payload: &str, #[case] expected: SmsEvent) {
    let wh = TwilioRequestParserTest.parse(payload).unwrap();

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
fn testEmptySecretIsRejected() {
    let test = TwilioRequestParserTest;
    let mut request = test.create_request(DELIVERED).unwrap();

    let error = test
        .create_request_parser()
        .parse(&mut request, "")
        .unwrap_err();

    let Error::Bridge { class, .. } = &error else {
        panic!("a notifier exception, got {error:?}");
    };
    assert_eq!(
        "Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException",
        class
    );
    assert_eq!("A non-empty secret is required.", error.message());
}

/// `computeTwilioSignature($url, $params, $secret)`.
fn compute_twilio_signature(url: &str, params: &PhpArray, secret: &str) -> String {
    let mut params = params.clone();
    params.ksort();
    let mut data = url.to_owned();
    for (key, value) in params.iter() {
        data.push_str(&String::from_utf8_lossy(&key.bytes()));
        data.push_str(&text(value));
    }

    base64::encode(&hash_hmac_binary("sha1", data.as_bytes(), secret.as_bytes()).unwrap())
}

/// The parsed event of a request signed for `$url`.
fn parse_signed(url: &str) -> Option<Parsed> {
    let secret = "s3cret-token";
    let signature = compute_twilio_signature(url, &params(), secret);

    let mut request = request(
        url,
        params(),
        &[
            ("Content-Type", "application/x-www-form-urlencoded"),
            ("HTTP_X-Twilio-Signature", &signature),
        ],
        "",
    );

    TwilioRequestParser.parse(&mut request, secret).unwrap()
}

#[test]
fn testValidSignatureIsAccepted() {
    let event = parse_signed("https://example.com/webhook");

    let Some(Parsed::Event(event)) = event else {
        panic!("an event: {event:?}");
    };
    assert_eq!("SM1234", event.get_id());
}

#[test]
fn testQueryStringIsSignedAsSent() {
    let event = parse_signed("https://example.com/webhook?foo=1&bar=2");

    let Some(Parsed::Event(event)) = event else {
        panic!("an event: {event:?}");
    };
    assert_eq!("SM1234", event.get_id());
}

/// The error of a parse, which must be a `RejectWebhookException`.
fn rejected(mut request: Request) -> Error {
    let error = TwilioRequestParser
        .parse(&mut request, "s3cret-token")
        .unwrap_err();
    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    error
}

#[test]
fn testMissingSignatureHeaderIsRejected() {
    rejected(request(
        "https://example.com/webhook",
        params(),
        &[("Content-Type", "application/x-www-form-urlencoded")],
        "",
    ));
}

#[test]
fn testBadSignatureIsRejected() {
    let signature = String::from_utf8(base64::encode(b"not-the-right-mac").into_bytes()).unwrap();
    rejected(request(
        "https://example.com/webhook",
        params(),
        &[
            ("Content-Type", "application/x-www-form-urlencoded"),
            ("HTTP_X-Twilio-Signature", &signature),
        ],
        "",
    ));
}

#[test]
fn testJsonContentTypeIsRejected() {
    let error = rejected(request(
        "https://example.com/webhook",
        PhpArray::new(),
        &[("Content-Type", "application/json")],
        r#"{"MessageSid":"SM1234","MessageStatus":"delivered","To":"+15555550100"}"#,
    ));
    assert_eq!("Payload is malformed.", error.message());
}
