//! Port of `SweegoRequestParserTest` (`#[Group('time-sensitive')]`:
//! `ClockMock` is php-value's mocked clock).
//!
//! Upstream: symfony/sweego-notifier Tests/Webhook/SweegoRequestParserTest.php

use php_value::{PhpArray, PhpString, Value, clock};
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_remote_event::Event;
use symfony_remote_event::event::SmsEvent;
use symfony_sweego_notifier::webhook::SweegoRequestParser;
use symfony_webhook::client::{Parsed, RequestParserInterface};
use symfony_webhook::test::AbstractRequestParserTestCase;
use symfony_webhook::{Error, ExceptionClass, Result};

const SECRET: &str = "GvLY88Uyj70jQm3fUwYyWmAaiz98wWim";

const TIMESTAMP: i64 = 1_725_290_740;

/// `Fixtures/sent.json`.
pub const SENT: &str = include_str!("fixtures/sent.json");

/// `Request::create('/', 'POST', [], [], [], $server, $payload)`.
pub fn request(server: &[(&str, &str)], payload: &str) -> Result<Request> {
    let mut bag = PhpArray::new();
    for (key, value) in server {
        bag.insert(*key, Value::from(*value));
    }
    Ok(Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server: bag,
            content: payload.into(),
            ..Create::default()
        },
    )?)
}

struct SweegoRequestParserTest;

impl AbstractRequestParserTestCase for SweegoRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(SweegoRequestParser)
    }

    fn get_secret(&self) -> String {
        SECRET.to_owned()
    }

    /// Upstream also calls `ClockMock::withClockMock(1725290740)` here; the
    /// tests hold that mock (a guard) while they parse.
    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_webhook-id", "a5ccc627-6e43-4012-bb29-f1bfe3a3d13e"),
                ("HTTP_webhook-timestamp", "1725290740"),
                (
                    "HTTP_webhook-signature",
                    "qL7CgyWXWDvo031SgV1IH0IdwgiL9mh3jVKNxjqsLkI=",
                ),
            ],
            payload,
        )
    }
}

/// `Fixtures/sent.php`: the expected event.
fn sent() -> SmsEvent {
    let Ok(Value::Array(payload)) = php_value::json::decode_assoc(SENT.as_bytes(), 512, true)
    else {
        panic!("a JSON object");
    };
    let mut wh = SmsEvent::new(
        SmsEvent::DELIVERED,
        "03-f237cd16-a013-4e35-a279-c9eaa994e82b",
        payload,
    );
    wh.set_recipient_phone("0033612345678");
    wh
}

/// `AbstractRequestParserTestCase::testParse()`, one case per fixture.
#[rstest]
#[case::sent(SENT, sent())]
fn testParse(#[case] payload: &str, #[case] expected: SmsEvent) {
    let _clock = clock::mock(TIMESTAMP);

    let wh = SweegoRequestParserTest.parse(payload).unwrap();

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

#[rstest]
#[case::too_old(301)]
#[case::too_far_in_the_future(-301)]
fn testRejectSignedRequestWithStaleTimestamp(#[case] offset: i64) {
    let test = SweegoRequestParserTest;
    let mut request = test.create_request(SENT).unwrap();
    let _clock = clock::mock(TIMESTAMP + offset);

    let error = test
        .create_request_parser()
        .parse(&mut request, &test.get_secret())
        .unwrap_err();

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    assert_eq!(
        "Timestamp is outside the allowed time window.",
        error.message()
    );
}

#[rstest]
#[case::at_the_past_edge(300)]
#[case::at_the_future_edge(-300)]
fn testAcceptSignedRequestWithinTolerance(#[case] offset: i64) {
    let test = SweegoRequestParserTest;
    let mut request = test.create_request(SENT).unwrap();
    let _clock = clock::mock(TIMESTAMP + offset);

    assert!(
        test.create_request_parser()
            .parse(&mut request, &test.get_secret())
            .unwrap()
            .is_some()
    );
}

#[test]
fn testRequestSignedWithAnEmptySecretIsRejected() {
    let test = SweegoRequestParserTest;
    let _clock = clock::mock(TIMESTAMP);
    let mut request = test.create_request(SENT).unwrap();
    request
        .headers_mut()
        .set(
            b"webhook-signature",
            "k7SwzHXZqVKNvCpp6HwGS/5aDZ6NraYnKmVkBdx7MHE=",
            true,
        )
        .unwrap();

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

#[test]
fn testRejectForgedSignatureBeforeParsingThePayload() {
    let test = SweegoRequestParserTest;
    let _clock = clock::mock(TIMESTAMP);
    let mut request = test.create_request("1").unwrap();
    request
        .headers_mut()
        .set(
            b"webhook-signature",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            true,
        )
        .unwrap();

    let error = test
        .create_request_parser()
        .parse(&mut request, &test.get_secret())
        .unwrap_err();

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    assert_eq!("Invalid signature.", error.message());
}
