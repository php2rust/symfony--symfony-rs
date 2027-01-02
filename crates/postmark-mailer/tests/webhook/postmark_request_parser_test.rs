//! Port of Symfony\Component\Mailer\Bridge\Postmark\Tests\Webhook\PostmarkRequestParserTest.php.
//!
//! Upstream: symfony/postmark-mailer Tests/Webhook/PostmarkRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64, json};
use php2rs_rustfony_postmark_mailer::remote_event::PostmarkPayloadConverter;
use php2rs_rustfony_postmark_mailer::webhook::PostmarkRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_mailer::test::api::array;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, assert_rejected, equals_recorded, recorded_fixture,
};
use symfony_webhook::{Error, ExceptionClass, Result};

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `Fixtures/delivery.json`.
fn delivery() -> String {
    recorded_fixture(fixtures(), "delivery.json").payload
}

/// `'Basic '.base64_encode($credentials)`.
fn basic(credentials: &str) -> String {
    format!("Basic {}", base64::encode(credentials.as_bytes()))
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

struct PostmarkRequestParserTest;

impl AbstractRequestParserTestCase for PostmarkRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(PostmarkRequestParser::new(PostmarkPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "symfony:top-secret".to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                ("REMOTE_ADDR", "3.134.147.250"),
                ("HTTP_Authorization", &basic("symfony:top-secret")),
            ],
            payload,
        )
    }
}

/// `getPayloads()`: every fixture of `Fixtures/`.
#[rstest]
#[case::bounce("bounce.json")]
#[case::delivery("delivery.json")]
#[case::link_click("link_click.json")]
#[case::open("open.json")]
#[case::spam_complaint("spam_complaint.json")]
#[case::subscription_change("subscription_change.json")]
#[case::subscription_change_manual_suppression("subscription_change_manual_suppression.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = PostmarkRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[test]
fn testProviderIpsExcludesLocalhost() {
    assert!(!PostmarkRequestParser::PROVIDER_IPS.contains(&"127.0.0.1"));
}

#[test]
fn testDefaultRejectsLocalhost() {
    let parser = PostmarkRequestParser::new(PostmarkPayloadConverter);
    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            ("REMOTE_ADDR", "127.0.0.1"),
        ],
        &delivery(),
    )
    .expect("a request");

    let error = parser
        .parse(&mut request, "")
        .expect_err("a RejectWebhookException");

    assert_eq!(Some(ExceptionClass::RejectWebhook), rejection(&error).0);
}

#[test]
fn testAcceptsExplicitlyAllowedIp() {
    let parser = PostmarkRequestParser::with_allowed_ips(PostmarkPayloadConverter, ["127.0.0.1"]);
    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            ("REMOTE_ADDR", "127.0.0.1"),
        ],
        &delivery(),
    )
    .expect("a request");

    assert!(parser.parse(&mut request, "").expect("parsed").is_some());
}

/// The rejection of a delivery request with `credentials` (none: no
/// `Authorization` header) when the secret is `symfony:top-secret`.
fn rejected_credentials(credentials: Option<&str>) -> (Option<ExceptionClass>, String) {
    let parser = PostmarkRequestParser::new(PostmarkPayloadConverter);
    let authorization = credentials.map(basic);
    let mut server = vec![
        ("Content-Type", "application/json"),
        ("REMOTE_ADDR", "3.134.147.250"),
    ];
    if let Some(authorization) = &authorization {
        server.push(("HTTP_Authorization", authorization));
    }
    let mut request = request(&server, &delivery()).expect("a request");

    rejection(
        &parser
            .parse(&mut request, "symfony:top-secret")
            .expect_err("a RejectWebhookException"),
    )
}

#[test]
fn testRejectMissingCredentials() {
    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Invalid credentials.".to_owned()
        ),
        rejected_credentials(None)
    );
}

#[test]
fn testRejectWrongSecret() {
    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Invalid credentials.".to_owned()
        ),
        rejected_credentials(Some("symfony:wrong-secret"))
    );
}

#[test]
fn testRejectsReactivation() {
    let payload = recorded_fixture(fixtures(), "subscription_change_manual_suppression.json")
        .payload
        .replace("\"SuppressSending\": true", "\"SuppressSending\": false")
        .replace("\"ManualSuppression\"", "null");

    assert_rejected(
        PostmarkRequestParserTest.parse(&payload),
        "Unsupported subscription reactivation.",
    );
}

#[test]
fn testRejectsDeliveryWithoutMessageId() {
    let Value::Array(mut payload) = array(&delivery()) else {
        panic!("a JSON object");
    };
    payload.insert("MessageID", Value::Null);
    let payload = json::encode(&Value::Array(payload), 0, 512)
        .expect("encoded")
        .json
        .expect("JSON");

    assert_rejected(
        PostmarkRequestParserTest.parse(&payload),
        "Payload is malformed.",
    );
}
