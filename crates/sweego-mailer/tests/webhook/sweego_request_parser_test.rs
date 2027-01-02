//! Port of Symfony\Component\Mailer\Bridge\Sweego\Tests\Webhook\SweegoRequestParserTest.php.
//!
//! Upstream: symfony/sweego-mailer Tests/Webhook/SweegoRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64, clock};
use php2rs_rustfony_sweego_mailer::remote_event::SweegoPayloadConverter;
use php2rs_rustfony_sweego_mailer::webhook::SweegoRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::hash::hash_hmac_binary;
use symfony_webhook::test::{AbstractRequestParserTestCase, equals_recorded, recorded_fixture};
use symfony_webhook::{Error, ExceptionClass, Result};

const SECRET: &str = "GvLY88Uyj70jQm3fUwYyWmAaiz98wWim";
const WEBHOOK_ID: &str = "9f26b9d0-13d7-410c-ba04-5019cd30e6d0";

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
pub fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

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
        Box::new(SweegoRequestParser::new(SweegoPayloadConverter))
    }

    fn get_secret(&self) -> String {
        SECRET.to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        let timestamp = clock::time().to_string();
        let content_to_sign = format!("{WEBHOOK_ID}.{timestamp}.{payload}");

        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_webhook-id", WEBHOOK_ID),
                ("HTTP_webhook-timestamp", &timestamp),
                (
                    "HTTP_webhook-signature",
                    &base64::encode(&hash_hmac_binary(
                        "sha256",
                        content_to_sign.as_bytes(),
                        &base64::decode(SECRET.as_bytes()),
                    )?),
                ),
            ],
            payload,
        )
    }
}

#[rstest]
#[case::complaint("complaint.json")]
#[case::delivered("delivered.json")]
#[case::email_clicked("email_clicked.json")]
#[case::email_opened("email_opened.json")]
#[case::email_sent("email_sent.json")]
#[case::hard_bounce("hard_bounce.json")]
#[case::list_unsub("list_unsub.json")]
#[case::soft_bounce("soft-bounce.json")]
#[case::soft_bounce_underscore("soft_bounce.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = SweegoRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

/// The change of v8.1.9 has no upstream test.
#[test]
fn a_timestamp_with_fractional_seconds_is_accepted() {
    let payload = recorded_fixture(fixtures(), "delivered.json").payload;
    let fractional = payload.replacen("+00:00\"", ".123456+00:00\"", 1);
    assert_ne!(payload, fractional);

    let parsed = SweegoRequestParserTest.parse(&fractional);

    assert!(parsed.is_ok(), "{:?}", parsed.err());
}

#[test]
fn testRequestSignedWithAnEmptySecretIsRejected() {
    let payload = recorded_fixture(fixtures(), "delivered.json").payload;
    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            ("HTTP_webhook-id", WEBHOOK_ID),
            ("HTTP_webhook-timestamp", "1723737959"),
            (
                "HTTP_webhook-signature",
                "uN8Pj2+RzSIzQh/FCnOLEmE40qcRFGuPuenm1t0DPk8=",
            ),
        ],
        &payload,
    )
    .expect("a request");

    let error = SweegoRequestParserTest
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
    let test = SweegoRequestParserTest;
    let mut request = test.create_request("1").expect("a request");
    request
        .headers_mut()
        .set(
            b"webhook-signature",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            true,
        )
        .expect("set");

    let error = test
        .create_request_parser()
        .parse(&mut request, &test.get_secret())
        .expect_err("a RejectWebhookException");

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    assert_eq!("Invalid signature.", error.message());
}
