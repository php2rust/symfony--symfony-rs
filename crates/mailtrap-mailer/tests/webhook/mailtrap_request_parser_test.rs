//! Port of Symfony\Component\Mailer\Bridge\Mailtrap\Tests\Webhook\MailtrapRequestParserTest.php.
//!
//! Upstream: symfony/mailtrap-mailer Tests/Webhook/MailtrapRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, json};
use php2rs_rustfony_mailtrap_mailer::remote_event::MailtrapPayloadConverter;
use php2rs_rustfony_mailtrap_mailer::webhook::MailtrapRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_mailer::test::api::{array, path};
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::hash::hash_hmac;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, assert_rejected, equals_recorded, event_names, recorded_fixture,
};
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

/// `json_decode(file_get_contents($fixture), true)['events'][$index]`.
fn fixture_event(name: &str, index: i64) -> Value {
    let payload = array(&recorded_fixture(fixtures(), name).payload);
    path(&payload, &format!("events.{index}")).clone()
}

/// `['event' => $name] + $event`.
fn renamed(event: &Value, name: &str) -> Value {
    let Value::Array(event) = event else {
        panic!("an event, got {event:?}");
    };
    let mut renamed = event.clone();
    renamed.insert("event", Value::from(name));
    Value::Array(renamed)
}

/// `json_encode(['events' => $events])`.
fn batch(events: impl IntoIterator<Item = Value>) -> String {
    let mut payload = PhpArray::new();
    payload.insert("events", Value::Array(PhpArray::list(events)));
    json::encode(&Value::Array(payload), 0, 512)
        .expect("encoded")
        .json
        .expect("JSON")
}

#[test]
fn testUnsupportedEventDoesNotDiscardTheOtherEventsOfTheBatch() {
    let bounce = fixture_event("batch.json", 0);
    let click = fixture_event("batch.json", 1);
    let unsupported = renamed(&click, "subscription preferences update");

    let events = MailtrapRequestParserTest
        .parse(&batch([unsupported.clone(), bounce, unsupported, click]))
        .expect("parsed");

    assert_eq!(vec!["bounce", "click"], event_names(events.as_ref()));
}

#[test]
fn testBatchWithUnsupportedEventsOnlyIsRejected() {
    let click = fixture_event("click.json", 0);

    assert_rejected(
        MailtrapRequestParserTest.parse(&batch([
            renamed(&click, "first"),
            renamed(&click, "second"),
        ])),
        "Unsupported event \"first\".",
    );
}

#[test]
fn testSuccessfulResponseIsA200() {
    assert_eq!(
        200,
        MailtrapRequestParserTest
            .create_request_parser()
            .create_successful_response(None)
            .expect("a response")
            .get_status_code()
    );
}
