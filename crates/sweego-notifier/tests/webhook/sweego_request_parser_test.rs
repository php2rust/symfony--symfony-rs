//! Port of `SweegoRequestParserTest` (`#[Group('time-sensitive')]`:
//! `ClockMock` is php-value's mocked clock).
//!
//! Upstream: symfony/sweego-notifier Tests/Webhook/SweegoRequestParserTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64, clock};
use php2rs_rustfony_sweego_notifier::webhook::SweegoRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_remote_event::Event;
use symfony_remote_event::event::SmsEvent;
use symfony_webhook::client::{Parsed, RequestParserInterface};
use symfony_webhook::hash::hash_hmac_binary;
use symfony_webhook::test::{AbstractRequestParserTestCase, mock_clock};
use symfony_webhook::{Error, ExceptionClass, Result};

const SECRET: &str = "GvLY88Uyj70jQm3fUwYyWmAaiz98wWim";

const TIMESTAMP: i64 = 1_725_290_740;

/// `Fixtures/sent.json`.
pub const SENT: &str = include_str!("fixtures/sent.json");

/// `Fixtures/clicked.json`.
const CLICKED: &str = include_str!("fixtures/clicked.json");

/// `Fixtures/stop.json`.
const STOP: &str = include_str!("fixtures/stop.json");

/// `Fixtures/undelivered.json`.
const UNDELIVERED: &str = include_str!("fixtures/undelivered.json");

const WEBHOOK_ID: &str = "a5ccc627-6e43-4012-bb29-f1bfe3a3d13e";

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
        Box::new(SweegoRequestParser::new())
    }

    fn get_secret(&self) -> String {
        SECRET.to_owned()
    }

    /// Upstream also calls `ClockMock::withClockMock(1725290740)` here; the
    /// tests hold that mock (a guard) while they parse.
    fn create_request(&self, payload: &str) -> Result<Request> {
        let signature = base64::encode(&hash_hmac_binary(
            "sha256",
            format!("{WEBHOOK_ID}.{TIMESTAMP}.{payload}").as_bytes(),
            &base64::decode(SECRET.as_bytes()),
        )?);
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_webhook-id", WEBHOOK_ID),
                ("HTTP_webhook-timestamp", &TIMESTAMP.to_string()),
                ("HTTP_webhook-signature", &signature),
            ],
            payload,
        )
    }
}

/// `Fixtures/<name>.php`: the expected event.
fn expected(name: &str, payload: &str) -> SmsEvent {
    let Ok(Value::Array(payload)) =
        php2rs_compatibility_tools::value::json::decode_assoc(payload.as_bytes(), 512, true)
    else {
        panic!("a JSON object");
    };
    let mut wh = SmsEvent::new(name, "03-f237cd16-a013-4e35-a279-c9eaa994e82b", payload);
    wh.set_recipient_phone("0033612345678");
    wh
}

/// `AbstractRequestParserTestCase::testParse()`, one case per fixture.
#[rstest]
#[case::clicked(CLICKED, expected(SmsEvent::CLICKED, CLICKED))]
#[case::sent(SENT, expected(SmsEvent::DELIVERED, SENT))]
#[case::stop(STOP, expected(SmsEvent::UNSUBSCRIBED, STOP))]
#[case::undelivered(UNDELIVERED, expected(SmsEvent::FAILED, UNDELIVERED))]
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
fn testTheTimestampIsCheckedAgainstTheGivenClock() {
    let test = SweegoRequestParserTest;
    let mut request = test.create_request(SENT).unwrap();
    let _clock = clock::mock(TIMESTAMP + 86400);

    let parser = SweegoRequestParser::new().with_clock(mock_clock(TIMESTAMP));

    assert!(
        parser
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

#[test]
fn testRejectUnsupportedEvent() {
    let _clock = clock::mock(TIMESTAMP);

    let error = SweegoRequestParserTest
        .parse(
            r#"{"event_type":"sms_unknown","swg_uid":"03-f237cd16-a013-4e35-a279-c9eaa994e82b","phone_number":"0033612345678"}"#,
        )
        .unwrap_err();

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    assert!(
        error
            .message()
            .contains("Unsupported event \"sms_unknown\"."),
        "{error}"
    );
}
