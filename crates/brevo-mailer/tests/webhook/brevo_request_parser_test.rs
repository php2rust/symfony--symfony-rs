//! Port of Symfony\Component\Mailer\Bridge\Brevo\Tests\Webhook\BrevoRequestParserTest.php.
//!
//! Upstream: symfony/brevo-mailer Tests/Webhook/BrevoRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64};
use php2rs_rustfony_brevo_mailer::remote_event::BrevoPayloadConverter;
use php2rs_rustfony_brevo_mailer::webhook::BrevoRequestParser;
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

/// `Fixtures/hard_bounce.json`.
fn hard_bounce() -> String {
    recorded_fixture(fixtures(), "hard_bounce.json").payload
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

struct BrevoRequestParserTest;

impl AbstractRequestParserTestCase for BrevoRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(BrevoRequestParser::default())
    }

    fn get_secret(&self) -> String {
        ":top-secret".to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        Ok(request(
            &[
                ("Content-Type", "application/json"),
                ("REMOTE_ADDR", "1.179.112.5"),
                ("HTTP_Authorization", &basic(":top-secret")),
            ],
            payload,
        ))
    }
}

#[rstest]
#[case::blocked("blocked.json")]
#[case::click("click.json")]
#[case::complaint("complaint.json")]
#[case::defered("defered.json")]
#[case::delivered("delivered.json")]
#[case::error("error.json")]
#[case::hard_bounce("hard_bounce.json")]
#[case::invalid_email("invalid_email.json")]
#[case::marketing_click("marketing_click.json")]
#[case::marketing_delivered("marketing_delivered.json")]
#[case::marketing_spam("marketing_spam.json")]
#[case::marketing_unsubscribe("marketing_unsubscribe.json")]
#[case::opened("opened.json")]
#[case::proxy_open("proxy_open.json")]
#[case::request("request.json")]
#[case::request_without_tags("request_without_tags.json")]
#[case::soft_bounce("soft_bounce.json")]
#[case::spam("spam.json")]
#[case::unique_opened("unique_opened.json")]
#[case::unsubscribed("unsubscribed.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = BrevoRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[test]
fn testProviderIpsExcludesLocalhost() {
    assert!(!BrevoRequestParser::PROVIDER_IPS.contains(&"127.0.0.1"));
}

#[test]
fn testDefaultRejectsLocalhost() {
    let parser = BrevoRequestParser::default();
    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            ("REMOTE_ADDR", "127.0.0.1"),
            ("HTTP_Authorization", &basic(":top-secret")),
        ],
        &hard_bounce(),
    );

    let error = parser
        .parse(&mut request, ":top-secret")
        .expect_err("a RejectWebhookException");
    assert_eq!(Some(ExceptionClass::RejectWebhook), rejection(&error).0);
}

#[test]
fn testAcceptsExplicitlyAllowedIp() {
    let parser = BrevoRequestParser::new(BrevoPayloadConverter, ["127.0.0.1"]);
    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            ("REMOTE_ADDR", "127.0.0.1"),
            ("HTTP_Authorization", &basic(":top-secret")),
        ],
        &hard_bounce(),
    );

    assert!(
        parser
            .parse(&mut request, ":top-secret")
            .expect("parsed")
            .is_some()
    );
}

#[test]
fn testRejectMissingCredentials() {
    let parser = BrevoRequestParser::default();
    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            ("REMOTE_ADDR", "1.179.112.5"),
        ],
        &hard_bounce(),
    );

    let error = parser
        .parse(&mut request, ":top-secret")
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
fn testRejectWrongSecret() {
    let parser = BrevoRequestParser::default();
    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            ("REMOTE_ADDR", "1.179.112.5"),
            ("HTTP_Authorization", &basic(":wrong-secret")),
        ],
        &hard_bounce(),
    );

    let error = parser
        .parse(&mut request, ":top-secret")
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
fn testRejectMissingMessageIdAndCampaignId() {
    let test = BrevoRequestParserTest;
    let mut request = test
        .create_request(
            r#"{"id":814119,"event":"click","email":"example@gmail.com","ts_event":1734082566}"#,
        )
        .expect("a request");

    let error = test
        .create_request_parser()
        .parse(&mut request, &test.get_secret())
        .expect_err("a RejectWebhookException");
    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Payload is malformed.".to_owned()
        ),
        rejection(&error)
    );
}
