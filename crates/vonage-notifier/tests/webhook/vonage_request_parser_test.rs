//! Port of `VonageRequestParserTest` (`#[Group('time-sensitive')]`:
//! `ClockMock` is php-value's mocked clock).
//!
//! Upstream: symfony/vonage-notifier Tests/Webhook/VonageRequestParserTest.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{Value, base64, clock};
use php2rs_rustfony_vonage_notifier::webhook::VonageRequestParser;
use rstest::rstest;
use sha2::{Digest, Sha256};
use symfony_http_foundation::request::Request;
use symfony_remote_event::Event;
use symfony_remote_event::event::SmsEvent;
use symfony_webhook::client::{Parsed, RequestParserInterface};
use symfony_webhook::hash::hash_hmac_binary;
use symfony_webhook::test::{AbstractRequestParserTestCase, default_request, mock_clock};
use symfony_webhook::{ExceptionClass, Result};

/// The `iat` claim of the tokens `createJwt()` makes.
const ISSUED_AT: i64 = 1_516_239_022;

/// `Fixtures/delivered.json`.
const DELIVERED: &str = include_str!("fixtures/delivered.json");
/// `Fixtures/rejected.json`.
const REJECTED: &str = include_str!("fixtures/rejected.json");
/// `Fixtures/undeliverable.json`.
const UNDELIVERABLE: &str = include_str!("fixtures/undeliverable.json");

/// `hash('sha256', $payload)`.
fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// `$encode`: base64url without padding.
fn encode(data: &[u8]) -> String {
    base64::encode(data)
        .replace('+', "-")
        .replace('/', "_")
        .replace('=', "")
}

/// `createJwt($claims)`; `claims` is the JSON of the claims before the
/// `iat`, `jti` and `iss` ones, with a trailing comma.
fn create_jwt(claims: &str) -> String {
    let jwt = format!(
        "{}.{}",
        encode(br#"{"alg":"HS256","typ":"JWT"}"#),
        encode(format!(r#"{{{claims}"iat":{ISSUED_AT},"jti":"jti","iss":"Vonage"}}"#).as_bytes())
    );
    let signature = hash_hmac_binary("sha256", jwt.as_bytes(), SECRET.as_bytes()).unwrap();

    format!("{jwt}.{}", encode(&signature))
}

const SECRET: &str = "secret-key";

/// `$request->headers->set($name, $value)`.
fn set_header(request: &mut Request, name: &str, value: &str) {
    request
        .headers_mut()
        .set(name.as_bytes(), value, true)
        .unwrap();
}

struct VonageRequestParserTest;

impl AbstractRequestParserTestCase for VonageRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(VonageRequestParser::new())
    }

    fn get_secret(&self) -> String {
        SECRET.to_owned()
    }

    /// Upstream also calls `ClockMock::withClockMock($iat)` here; the tests
    /// hold that mock (a guard) while they parse.
    fn create_request(&self, payload: &str) -> Result<Request> {
        let mut request = default_request(payload)?;
        let jwt = create_jwt(&format!(
            r#""payload_hash":"{}","#,
            sha256_hex(payload.as_bytes())
        ));
        set_header(&mut request, "Authorization", &format!("Bearer {jwt}"));
        Ok(request)
    }
}

/// `Fixtures/<name>.php`: the expected event.
fn expected(name: &str, payload: &str) -> SmsEvent {
    let Ok(Value::Array(payload)) =
        php2rs_compatibility_tools::value::json::decode_assoc(payload.as_bytes(), 512, true)
    else {
        panic!("a JSON object");
    };
    let mut wh = SmsEvent::new(name, "aaaaaaaa-bbbb-cccc-dddd-0123456789ab", payload);
    wh.set_recipient_phone("447700900000");
    wh
}

/// `AbstractRequestParserTestCase::testParse()`, one case per fixture.
#[rstest]
#[case::delivered(DELIVERED, expected(SmsEvent::DELIVERED, DELIVERED))]
#[case::rejected(REJECTED, expected(SmsEvent::FAILED, REJECTED))]
#[case::undeliverable(UNDELIVERABLE, expected(SmsEvent::FAILED, UNDELIVERABLE))]
fn testParse(#[case] payload: &str, #[case] expected: SmsEvent) {
    let _clock = clock::mock(ISSUED_AT);

    let wh = VonageRequestParserTest.parse(payload).unwrap();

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

/// The `RejectWebhookException` a parse of the request throws.
fn rejected(mut request: Request, message: &str) {
    let error = VonageRequestParser::new()
        .parse(&mut request, SECRET)
        .unwrap_err();
    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class),
        "{error:?}"
    );
    assert!(
        error.message().contains(message),
        "{:?} does not contain {message:?}",
        error.message()
    );
}

#[rstest]
#[case::too_old(301)]
#[case::too_far_in_the_future(-301)]
fn testRejectSignedRequestWithStaleTimestamp(#[case] offset: i64) {
    let request = VonageRequestParserTest.create_request(DELIVERED).unwrap();
    let _clock = clock::mock(ISSUED_AT + offset);

    rejected(request, "Timestamp is outside the allowed time window.");
}

#[rstest]
#[case::at_the_past_edge(300)]
#[case::at_the_future_edge(-300)]
fn testAcceptSignedRequestWithinTolerance(#[case] offset: i64) {
    let mut request = VonageRequestParserTest.create_request(DELIVERED).unwrap();
    let _clock = clock::mock(ISSUED_AT + offset);

    let parsed = VonageRequestParser::new()
        .parse(&mut request, SECRET)
        .unwrap();

    assert!(parsed.is_some());
}

#[test]
fn testTheTimestampIsCheckedAgainstTheGivenClock() {
    let mut request = VonageRequestParserTest.create_request(DELIVERED).unwrap();
    let _clock = clock::mock(ISSUED_AT + 86400);

    let parser = VonageRequestParser::new().with_clock(mock_clock(ISSUED_AT));

    assert!(parser.parse(&mut request, SECRET).unwrap().is_some());
}

#[test]
fn testMissingAuthorizationTokenThrows() {
    let mut request = VonageRequestParserTest.create_request("{}").unwrap();
    let _clock = clock::mock(ISSUED_AT);
    request.headers_mut().remove("Authorization");

    rejected(request, "Missing \"Authorization\" header");
}

#[test]
fn testInvalidAuthorizationTokenThrows() {
    let mut request = VonageRequestParserTest.create_request("{}").unwrap();
    let _clock = clock::mock(ISSUED_AT);
    set_header(&mut request, "Authorization", "Invalid Header");

    rejected(request, "Signature is wrong");
}

#[test]
fn testTamperedPayloadThrows() {
    let request = VonageRequestParserTest
        .create_request(
            r#"{"status":"delivered","message_uuid":"1","to":"447700900000","channel":"sms"}"#,
        )
        .unwrap();
    let _clock = clock::mock(ISSUED_AT);
    let authorization = request.headers().get("Authorization", None).unwrap();
    let mut request = default_request(
        r#"{"status":"rejected","message_uuid":"1","to":"447700900000","channel":"sms"}"#,
    )
    .unwrap();
    set_header(
        &mut request,
        "Authorization",
        &String::from_utf8_lossy(authorization.as_bytes()),
    );

    rejected(request, "Payload hash is wrong");
}

#[test]
fn testMissingPayloadHashThrows() {
    let mut request = VonageRequestParserTest
        .create_request(
            r#"{"status":"delivered","message_uuid":"1","to":"447700900000","channel":"sms"}"#,
        )
        .unwrap();
    let _clock = clock::mock(ISSUED_AT);
    set_header(
        &mut request,
        "Authorization",
        &format!("Bearer {}", create_jwt("")),
    );

    rejected(request, "Payload hash is wrong");
}
