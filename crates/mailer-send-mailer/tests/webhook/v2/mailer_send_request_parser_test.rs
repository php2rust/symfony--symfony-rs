//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Tests\Webhook\v2\MailerSendRequestParserTest.php.
//!
//! Upstream: symfony/mailer-send-mailer Tests/Webhook/v2/MailerSendRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_mailer_send_mailer::remote_event::MailerSendPayloadConverter;
use php2rs_rustfony_mailer_send_mailer::webhook::MailerSendRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::hash::hash_hmac;
use symfony_webhook::test::{AbstractRequestParserTestCase, equals_recorded, recorded_fixture};
use symfony_webhook::{Error, ExceptionClass, Result};

const SECRET: &str = "GvLY88Uyj70jQm3fUwYyWmAaiz98wWim";

/// The `webhook.test` ping, `json_encode()`d.
const WEBHOOK_TEST: &str = r#"{"type":"webhook.test","message":"This is a ping test message","created_at":"2026-04-08T12:19:27.608339Z"}"#;

/// The signature of [`WEBHOOK_TEST`] with `TEST_SECRET`.
const WEBHOOK_TEST_SIGNATURE: &str =
    "7fb29be5b1cdb588ee67fa43a0a9d1b394cbb9603a0ac0b87924649d715194c2";

/// The recorded `v2/Fixtures` (scripts/record.sh webhook-fixtures).
pub fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures_v2.json"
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

/// The webhook exception `error` is, as `(class, message)`.
pub fn rejection(error: &Error) -> (Option<ExceptionClass>, String) {
    (
        error.as_webhook().map(symfony_webhook::Exception::class),
        error.message(),
    )
}

/// The status code of the `RejectWebhookException` `error` is.
fn status_code(error: &Error) -> Option<i64> {
    error
        .as_webhook()
        .map(symfony_webhook::Exception::get_status_code)
}

struct MailerSendRequestParserTest;

impl AbstractRequestParserTestCase for MailerSendRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(MailerSendRequestParser::new(MailerSendPayloadConverter))
    }

    fn get_secret(&self) -> String {
        SECRET.to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        let signature = hash_hmac("sha256", payload.as_bytes(), SECRET.as_bytes())?;
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_Signature", &String::from_utf8_lossy(&signature)),
            ],
            payload,
        )
    }
}

/// `getPayloads()`: every fixture of `v2/Fixtures`.
#[rstest]
#[case::clicked("clicked.json")]
#[case::clicked_unique("clicked_unique.json")]
#[case::deferred("deferred.json")]
#[case::delivered("delivered.json")]
#[case::hard_bounced("hard_bounced.json")]
#[case::opened("opened.json")]
#[case::opened_unique("opened_unique.json")]
#[case::sent("sent.json")]
#[case::sent_email_key("sent_email_key.json")]
#[case::soft_bounced("soft_bounced.json")]
#[case::spam_complaint("spam_complaint.json")]
#[case::suppressed("suppressed.json")]
#[case::unsubscribed("unsubscribed.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = MailerSendRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[test]
fn testWebhookTest() {
    let mut request =
        request(&[("Content-Type", "application/json")], WEBHOOK_TEST).expect("a request");
    request
        .headers_mut()
        .set(b"Signature", WEBHOOK_TEST_SIGNATURE, true)
        .expect("set");

    let error = MailerSendRequestParserTest
        .create_request_parser()
        .parse(&mut request, MailerSendRequestParser::TEST_SECRET)
        .expect_err("a RejectWebhookException");

    assert_eq!(Some(202), status_code(&error));
}

#[test]
fn testWebhookTestIsAcceptedWithoutConfiguredSecret() {
    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            ("HTTP_Signature", WEBHOOK_TEST_SIGNATURE),
        ],
        WEBHOOK_TEST,
    )
    .expect("a request");

    let error = MailerSendRequestParserTest
        .create_request_parser()
        .parse(&mut request, "")
        .expect_err("A RejectWebhookException with a 202 status code should have been thrown.");

    assert_eq!(Some(202), status_code(&error));
}

#[test]
fn testRequestSignedWithAnEmptySecretIsRejected() {
    let payload = recorded_fixture(fixtures(), "sent.json").payload;
    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            (
                "HTTP_Signature",
                "4da13a6cb012056c0f858fd06f8f02bd3568cc2c0e754bc01617dc0c28c0f380",
            ),
        ],
        &payload,
    )
    .expect("a request");

    let error = MailerSendRequestParserTest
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
