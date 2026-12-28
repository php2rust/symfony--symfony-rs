//! Port of Symfony\Component\Mailer\Bridge\Mailtrap\Tests\Webhook\MailtrapRequestParserTest.php.
//!
//! Upstream: symfony/mailtrap-mailer Tests/Webhook/MailtrapRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_mailtrap_mailer::remote_event::MailtrapPayloadConverter;
use php2rs_rustfony_mailtrap_mailer::webhook::MailtrapRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::hash::hash_hmac;
use symfony_webhook::test::{AbstractRequestParserTestCase, equals_recorded, recorded_fixture};
use symfony_webhook::{Error, ExceptionClass, Result};

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `hash_hmac('sha256', $payload, $secret)`.
fn signature(payload: &str, secret: &str) -> String {
    String::from_utf8(
        hash_hmac("sha256", payload.as_bytes(), secret.as_bytes()).expect("a signature"),
    )
    .expect("hex")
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

struct MailtrapRequestParserTest;

impl AbstractRequestParserTestCase for MailtrapRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(MailtrapRequestParser::new(MailtrapPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "top-secret".to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_Mailtrap-Signature", &signature(payload, "top-secret")),
            ],
            payload,
        )
    }
}

/// `getPayloads()`: every fixture of `Fixtures/`.
#[rstest]
#[case::batch("batch.json")]
#[case::bounce("bounce.json")]
#[case::click("click.json")]
#[case::delivery("delivery.json")]
#[case::open("open.json")]
#[case::reject("reject.json")]
#[case::soft_bounce("soft_bounce.json")]
#[case::spam("spam.json")]
#[case::suspension("suspension.json")]
#[case::unsubscribe("unsubscribe.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = MailtrapRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

/// The error of parsing `Fixtures/delivery.json` with the `signature`
/// header (none when `None`) and `secret`.
fn delivery_error(signature: Option<&str>, secret: &str) -> Error {
    let payload = recorded_fixture(fixtures(), "delivery.json").payload;
    let mut server = vec![("Content-Type", "application/json")];
    if let Some(signature) = signature {
        server.push(("HTTP_Mailtrap-Signature", signature));
    }
    let mut request = request(&server, &payload).expect("a request");

    MailtrapRequestParser::new(MailtrapPayloadConverter)
        .parse(&mut request, secret)
        .expect_err("an exception")
}

/// The webhook exception class and message of `error`.
fn rejection(error: &Error) -> (Option<ExceptionClass>, String) {
    (
        error.as_webhook().map(symfony_webhook::Exception::class),
        error.message(),
    )
}

#[test]
fn testRejectMissingSignature() {
    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Signature is required.".to_owned()
        ),
        rejection(&delivery_error(None, "top-secret"))
    );
}

#[test]
fn testRejectWrongSecret() {
    let payload = recorded_fixture(fixtures(), "delivery.json").payload;
    let wrong = signature(&payload, "wrong-secret");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Signature is wrong.".to_owned()
        ),
        rejection(&delivery_error(Some(&wrong), "top-secret"))
    );
}

#[test]
fn testRequestSignedWithAnEmptySecretIsRejected() {
    let error = delivery_error(
        Some("beb0cf17a6314aa51243ae6cfd66809bff36fa6764311d16bdd3d8c68601567c"),
        "",
    );

    let Error::Bridge { class, .. } = &error else {
        panic!("a mailer exception, got {error:?}");
    };
    assert_eq!(
        "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException",
        class
    );
    assert_eq!("A non-empty secret is required.", error.message());
}
