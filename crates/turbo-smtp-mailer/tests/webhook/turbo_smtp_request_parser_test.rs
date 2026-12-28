//! Port of Symfony\Component\Mailer\Bridge\TurboSmtp\Tests\Webhook\TurboSmtpRequestParserTest.php.
//!
//! Upstream: symfony/turbo-smtp-mailer Tests/Webhook/TurboSmtpRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64};
use php2rs_rustfony_turbo_smtp_mailer::remote_event::TurboSmtpPayloadConverter;
use php2rs_rustfony_turbo_smtp_mailer::webhook::TurboSmtpRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{AbstractRequestParserTestCase, equals_recorded, recorded_fixture};
use symfony_webhook::{Error, ExceptionClass, Result};

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `'Basic '.base64_encode($credentials)`.
fn basic(credentials: &str) -> String {
    format!("Basic {}", base64::encode(credentials.as_bytes()))
}

/// `Request::create('/', 'POST', [], [], [], $server, $payload)`.
fn request(server: &[(&str, &str)], payload: &str) -> Request {
    let mut bag = PhpArray::new();
    for (key, value) in server {
        bag.insert(*key, Value::from(*value));
    }
    Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server: bag,
            content: payload.into(),
            ..Create::default()
        },
    )
    .expect("a request")
}

/// The webhook exception `error` is, as `(class, message)`.
fn rejection(error: &Error) -> (Option<ExceptionClass>, String) {
    (
        error.as_webhook().map(symfony_webhook::Exception::class),
        error.message(),
    )
}

struct TurboSmtpRequestParserTest;

impl AbstractRequestParserTestCase for TurboSmtpRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(TurboSmtpRequestParser::new(TurboSmtpPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "symfony:top-secret".to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        Ok(request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_Authorization", &basic("symfony:top-secret")),
            ],
            payload,
        ))
    }
}

#[rstest]
#[case::bounced("bounced.json")]
#[case::clicked("clicked.json")]
#[case::deferred("deferred.json")]
#[case::delivered("delivered.json")]
#[case::dropped("dropped.json")]
#[case::opened("opened.json")]
#[case::processed("processed.json")]
#[case::report("report.json")]
#[case::unsubscribed("unsubscribed.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = TurboSmtpRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[track_caller]
fn assert_rejected(server: &[(&str, &str)]) {
    let parser = TurboSmtpRequestParser::new(TurboSmtpPayloadConverter);
    let mut request = request(
        server,
        &recorded_fixture(fixtures(), "delivered.json").payload,
    );

    let error = parser
        .parse(&mut request, "symfony:top-secret")
        .expect_err("a RejectWebhookException");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Invalid credentials.".to_owned()
        ),
        rejection(&error)
    );
}

#[test]
fn testRejectMissingCredentials() {
    assert_rejected(&[("Content-Type", "application/json")]);
}

#[test]
fn testRejectWrongSecret() {
    assert_rejected(&[
        ("Content-Type", "application/json"),
        ("HTTP_Authorization", &basic("symfony:wrong-secret")),
    ]);
}
