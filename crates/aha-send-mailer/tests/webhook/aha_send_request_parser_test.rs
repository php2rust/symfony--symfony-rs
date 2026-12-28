//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Tests\Webhook\AhaSendRequestParserTest.php
//! (`#[Group('time-sensitive')]`: `ClockMock` is php-value's mocked clock).
//!
//! Upstream: symfony/aha-send-mailer Tests/Webhook/AhaSendRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::json::JSON_UNESCAPED_SLASHES;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64, clock, json};
use php2rs_rustfony_aha_send_mailer::remote_event::AhaSendPayloadConverter;
use php2rs_rustfony_aha_send_mailer::webhook::AhaSendRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{ContentValue, Create, Request};
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::hash::hash_hmac_binary;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, equals_recorded, mock_clock, recorded_fixture,
};
use symfony_webhook::{Error, ExceptionClass, Result};

const SECRET: &str = "nxLe:L:fZLb7J_Wb3uFeWX/&z4Ed#9&DxPL%Ud&:jhpAW1gLaR%AEFwfKnwp60cC";

/// `Fixtures/<type>_headers.txt`: `webhook-id`, `webhook-timestamp` and
/// `webhook-signature`.
const HEADERS: [(&str, &str, &str, &str); 7] = [
    (
        "bounced",
        "ijDIIJKmF2EmV9oZ7B9t5Uwx9rEB0coJAGeVxhJgyU0UBIWeXcyzMgW6KfG3Iwel",
        "1730057863",
        "v1,eY+xFpew7iX16FK8dPLWepQ9XVpSmzLBlUx7fqLBStw=",
    ),
    (
        "clicked",
        "rxIB4LsE0TB0OxIyQQuEHhZ3GEIgYOKVlJ0u30g5xiEFQ8NiZqIsE9Vl8KDUtvy9",
        "1730140201",
        "v1,xGcu5GnTMTlN8qUGvKu8vu8bzTvMQfVoR6UReFjacis=",
    ),
    (
        "delivered",
        "mA5gq7fS2T3jAVOpJZVHX077DYrpZv3IOe0CULKb2aBIqgAxZoRpuWYeEgZQdK3m",
        "1730057850",
        "v1,vqb6WYaPO7TO47N1/X9TGUmPcoHfAM9TpBgCM3TmaQI=",
    ),
    (
        "opened",
        "CbxBj2jz0iDsncSDo4cQROSnRG2UaArVNKRyd6vq8Ds7MbYf0Wnu9tBC0HbTTtNO",
        "1730140201",
        "v1,qxyLy8OGBe0vs1T7ht/0XbMNlsPClvqQJL5Es7qQWu4=",
    ),
    (
        "reception",
        "0WLfjto3SldBI7vODvV6y9XTAFcNLQeyLzj0ZM2YEDeLWOI43L0ulHgXwtVNu0pG",
        "1730057850",
        "v1,/ILaCCEKLOaeH8rL9TT8zkgeoWwMnRy41JdwlVo5ZSk=",
    ),
    (
        "suppressed",
        "Gg09J0HB07f8gd7pi6B6JSh0tU6jVrc0j8JpVfXaTOV7w9bb7bcDc0upcqEsSTXd",
        "1730057850",
        "v1,SkV4R0DJccOQJ0pzXadnNtIIDzH7rAduPVOaXvVk/Ss=",
    ),
    (
        "transient_error",
        "2J5f1ZkzTKDOhfoVWkQzUn5cE0Vn0B22fJOnHfPXSmnL5i7lMi0CwE3x5DZQdtAt",
        "1730057850",
        "v1,dTzgUl/tlyRltFj3HJ66m8qn4GngYJsafNiEks2hQWk=",
    ),
];

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `Fixtures/delivered.json`.
fn delivered() -> String {
    recorded_fixture(fixtures(), "delivered.json").payload
}

/// `json_decode($payload, true)`.
fn decode(payload: &str) -> PhpArray {
    match json::decode_assoc(payload.as_bytes(), 512, false) {
        Ok(Value::Array(array)) => array,
        _ => PhpArray::new(),
    }
}

/// The headers of the fixture of `$payloadArray['type']`.
fn headers_of(payload: &str) -> (&'static str, &'static str, &'static str) {
    let payload = decode(payload);
    let event_type = match payload.get(&"type".into()) {
        Some(Value::String(event_type)) => event_type.to_string_lossy().into_owned(),
        _ => String::new(),
    };
    let event_type = event_type.replace("message.", "");
    HEADERS
        .iter()
        .find(|(name, ..)| *name == event_type)
        .map(|&(_, id, timestamp, signature)| (id, timestamp, signature))
        .expect("a headers fixture")
}

/// `(int) $request->headers->get('webhook-timestamp')` of a fixture.
fn timestamp_of(payload: &str) -> i64 {
    headers_of(payload).1.parse().expect("a timestamp")
}

/// `Request::create('/', 'POST', [], [], [], $server, $payload)`.
fn request(server: &[(&str, &str)], payload: &str) -> Result<Request> {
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

/// The webhook exception `error` is, as `(class, message)`.
fn rejection(error: &Error) -> (Option<ExceptionClass>, String) {
    (
        error.as_webhook().map(symfony_webhook::Exception::class),
        error.message(),
    )
}

struct AhaSendRequestParserTest;

impl AbstractRequestParserTestCase for AhaSendRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(AhaSendRequestParser::new(AhaSendPayloadConverter))
    }

    fn get_secret(&self) -> String {
        SECRET.to_owned()
    }

    /// The headers of `Fixtures/<type>_headers.txt`, and the payload
    /// encoded again with `JSON_UNESCAPED_SLASHES`. Upstream also calls
    /// `ClockMock::withClockMock()` with the fixture's timestamp here; the
    /// tests hold that mock (a guard) while they parse.
    fn create_request(&self, payload: &str) -> Result<Request> {
        let (id, timestamp, signature) = headers_of(payload);
        let encoded = json::encode(&Value::Array(decode(payload)), JSON_UNESCAPED_SLASHES, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_webhook-id", id),
                ("HTTP_webhook-timestamp", timestamp),
                ("HTTP_webhook-signature", signature),
            ],
            &encoded,
        )
    }
}

impl AhaSendRequestParserTest {
    fn rejected(&self, request: &mut Request, secret: &str) -> (Option<ExceptionClass>, String) {
        rejection(
            &self
                .create_request_parser()
                .parse(request, secret)
                .expect_err("a RejectWebhookException"),
        )
    }
}

/// `getPayloads()`: the recorded fixtures.
#[rstest]
#[case::bounced("bounced.json")]
#[case::clicked("clicked.json")]
#[case::delivered("delivered.json")]
#[case::opened("opened.json")]
#[case::reception("reception.json")]
#[case::suppressed("suppressed.json")]
#[case::transient_error("transient_error.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);
    let _clock = clock::mock(timestamp_of(&fixture.payload));

    let parsed = AhaSendRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[rstest]
#[case::too_old(301)]
#[case::too_far_in_the_future(-301)]
fn testRejectSignedRequestWithStaleTimestamp(#[case] offset: i64) {
    let test = AhaSendRequestParserTest;
    let mut request = test.create_request(&delivered()).expect("a request");
    let _clock = clock::mock(timestamp_of(&delivered()) + offset);

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Timestamp is outside the allowed time window.".to_owned()
        ),
        test.rejected(&mut request, SECRET)
    );
}

#[rstest]
#[case::at_the_past_edge(300)]
#[case::at_the_future_edge(-300)]
fn testAcceptSignedRequestWithinTolerance(#[case] offset: i64) {
    let test = AhaSendRequestParserTest;
    let mut request = test.create_request(&delivered()).expect("a request");
    let _clock = clock::mock(timestamp_of(&delivered()) + offset);

    assert!(
        test.create_request_parser()
            .parse(&mut request, SECRET)
            .expect("parsed")
            .is_some()
    );
}

#[test]
fn testRequestSignedWithAnEmptySecretIsRejected() {
    let test = AhaSendRequestParserTest;
    let _clock = clock::mock(timestamp_of(&delivered()));
    let mut request = test.create_request(&delivered()).expect("a request");
    let header = |name: &str| {
        request
            .headers()
            .get(name, None)
            .map_or_else(Vec::new, |value| value.as_bytes().to_vec())
    };
    let mut signed_payload = header("webhook-id");
    signed_payload.push(b'.');
    signed_payload.extend(header("webhook-timestamp"));
    signed_payload.push(b'.');
    match request.get_content(false).expect("the content") {
        ContentValue::String(content) => signed_payload.extend_from_slice(content.as_bytes()),
        ContentValue::Resource(stream) => signed_payload.extend(stream.contents()),
    }
    let hash = hash_hmac_binary("sha256", &signed_payload, b"").expect("a hash");
    request
        .headers_mut()
        .set(
            b"webhook-signature",
            format!("v1,{}", base64::encode(&hash)).as_str(),
            true,
        )
        .expect("set");

    let error = test
        .create_request_parser()
        .parse(&mut request, "")
        .expect_err("an InvalidArgumentException");

    let Error::Bridge { class, .. } = &error else {
        panic!("a mailer exception, got {error:?}");
    };
    assert_eq!(
        "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException",
        class
    );
    assert_eq!("A non-empty secret is required.", error.message());
}

#[test]
fn testRejectForgedSignatureBeforeParsingThePayload() {
    let test = AhaSendRequestParserTest;
    let _clock = clock::mock(timestamp_of(&delivered()));
    // Request::create('/', 'POST', [], [], [], $request->server->all(), '1')
    let (id, timestamp, signature) = headers_of(&delivered());
    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            ("HTTP_webhook-id", id),
            ("HTTP_webhook-timestamp", timestamp),
            ("HTTP_webhook-signature", signature),
        ],
        "1",
    )
    .expect("a request");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Invalid signature".to_owned()
        ),
        test.rejected(&mut request, SECRET)
    );
}

#[test]
fn testTheTimestampIsCheckedAgainstTheGivenClock() {
    let mut request = AhaSendRequestParserTest
        .create_request(&delivered())
        .expect("a request");
    let timestamp = timestamp_of(&delivered());
    let _clock = clock::mock(timestamp + 86400);

    let parser =
        AhaSendRequestParser::new(AhaSendPayloadConverter).with_clock(mock_clock(timestamp));

    assert!(
        parser
            .parse(&mut request, SECRET)
            .expect("parsed")
            .is_some()
    );
}
