//! Port of Symfony\Component\Mailer\Bridge\Mailomat\Tests\Webhook\MailomatRequestParserTest.php.
//!
//! Upstream: symfony/mailomat-mailer Tests/Webhook/MailomatRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, clock};
use php2rs_rustfony_mailomat_mailer::remote_event::MailomatPayloadConverter;
use php2rs_rustfony_mailomat_mailer::webhook::MailomatRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::hash::hash_hmac;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, equals_recorded, mock_clock, recorded_fixture,
};
use symfony_webhook::{Error, ExceptionClass, Result};

const SECRET: &str = "NgD3IyUA0oLfkM5IyL8tdMNJeIYeBXOpAcnulN1du1aqh3jFbo766lKdJvMePUy5";
const EVENT_ID: &str = "1d958822-0934-4c6a-abc8-5defec4baa64";
const EVENT: &str = "delivered";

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

/// `$algo.'='.hash_hmac($algo, $data, $secret)`.
fn signature(algo: &str, data: &str, secret: &str) -> String {
    let hex = hash_hmac(algo, data.as_bytes(), secret.as_bytes()).expect("an algorithm");
    format!("{algo}={}", String::from_utf8_lossy(&hex))
}

/// `Request::create('/', 'POST', [], [], [], $server, $body)`.
fn request(server: &[(&str, &str)], body: &str) -> Request {
    let mut bag = PhpArray::new();
    for (key, value) in server {
        bag.insert(*key, Value::from(*value));
    }
    Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server: bag,
            content: body.into(),
            ..Create::default()
        },
    )
    .expect("a request")
}

/// `buildSignedRequest($body, $id, $event, $timestamp, $algo, $secret)`.
fn build_signed_request(
    body: &str,
    id: &str,
    event: &str,
    timestamp: &str,
    algo: &str,
    secret: &str,
) -> Request {
    let data = [id, event, timestamp].join(".");
    let signature = signature(algo, &data, secret);

    request(
        &[
            ("Content-Type", "application/json"),
            ("HTTP_X-MOM-Webhook-Event", event),
            ("HTTP_X-MOM-Webhook-ID", id),
            ("HTTP_X-MOM-Webhook-Signature", &signature),
            ("HTTP_X-MOM-Webhook-Timestamp", timestamp),
        ],
        body,
    )
}

/// The webhook exception `error` is, as `(class, message)`.
fn rejection(error: &Error) -> (Option<ExceptionClass>, String) {
    (
        error.as_webhook().map(symfony_webhook::Exception::class),
        error.message(),
    )
}

struct MailomatRequestParserTest;

impl AbstractRequestParserTestCase for MailomatRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(MailomatRequestParser::default())
    }

    fn get_secret(&self) -> String {
        SECRET.to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        Ok(build_signed_request(
            &payload.replace('\n', "\r\n"),
            EVENT_ID,
            EVENT,
            &clock::time().to_string(),
            "sha256",
            SECRET,
        ))
    }
}

impl MailomatRequestParserTest {
    fn rejected(&self, request: &mut Request) -> (Option<ExceptionClass>, String) {
        rejection(
            &self
                .create_request_parser()
                .parse(request, &self.get_secret())
                .expect_err("a RejectWebhookException"),
        )
    }
}

#[rstest]
#[case::accepted("accepted.json")]
#[case::clicked("clicked.json")]
#[case::delivered("delivered.json")]
#[case::failure_perm("failure_perm.json")]
#[case::not_accepted("not_accepted.json")]
#[case::opened("opened.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = MailomatRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[test]
fn testStaleTimestampIsRejected() {
    let body = r#"{"id":"x","eventType":"delivered","occurredAt":"2024-06-10T09:23:31+02:00","messageId":"a","recipient":"a@b"}"#;
    let mut request = build_signed_request(
        body,
        EVENT_ID,
        EVENT,
        &(clock::time() - 90000).to_string(),
        "sha256",
        SECRET,
    );

    let (class, message) = MailomatRequestParserTest.rejected(&mut request);
    assert_eq!(Some(ExceptionClass::RejectWebhook), class);
    assert!(message.contains("Timestamp"));
}

#[test]
fn testToleranceZeroDisablesTimestampCheck() {
    let body = r#"{"id":"x","eventType":"delivered","occurredAt":"2024-06-10T09:23:31+02:00","messageId":"a","recipient":"a@b"}"#;
    let mut request = build_signed_request(body, EVENT_ID, EVENT, "1718004211", "sha256", SECRET);

    let parser = MailomatRequestParser::new(MailomatPayloadConverter, 0);
    assert!(
        parser
            .parse(&mut request, SECRET)
            .expect("parsed")
            .is_some()
    );
}

#[test]
fn testTheTimestampIsCheckedAgainstTheGivenClock() {
    let payload = delivered().replace('\n', "\r\n");
    let mut request =
        build_signed_request(&payload, EVENT_ID, EVENT, "1718004211", "sha256", SECRET);
    let parser = MailomatRequestParser::new(MailomatPayloadConverter, 43200)
        .with_clock(mock_clock(1_718_004_211));

    assert!(
        parser
            .parse(&mut request, SECRET)
            .expect("parsed")
            .is_some()
    );
}

#[test]
fn testRejectsForgedSignature() {
    let test = MailomatRequestParserTest;
    let mut request = test.create_request(&delivered()).expect("a request");
    request
        .headers_mut()
        .set(
            b"X-MOM-Webhook-Signature",
            signature(
                "sha256",
                "1d958822-0934-4c6a-abc8-5defec4baa64.delivered.1718004211",
                "another-secret",
            )
            .as_str(),
            true,
        )
        .expect("set");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Signature is wrong.".to_owned()
        ),
        test.rejected(&mut request)
    );
}

#[test]
fn testRejectsMissingSignature() {
    let test = MailomatRequestParserTest;
    let mut request = test.create_request(&delivered()).expect("a request");
    request.headers_mut().remove("X-MOM-Webhook-Signature");

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        test.rejected(&mut request).0
    );
}

#[rstest]
#[case::md5("md5")]
#[case::sha1("sha1")]
#[case::sha512("sha512")]
fn testRejectsNonSha256Algorithm(#[case] algo: &str) {
    let test = MailomatRequestParserTest;
    let secret = test.get_secret();
    let timestamp = clock::time().to_string();
    let data = format!("1d958822-0934-4c6a-abc8-5defec4baa64.delivered.{timestamp}");

    let mut request = request(
        &[
            ("Content-Type", "application/json"),
            ("HTTP_X-MOM-Webhook-Event", "delivered"),
            (
                "HTTP_X-MOM-Webhook-ID",
                "1d958822-0934-4c6a-abc8-5defec4baa64",
            ),
            (
                "HTTP_X-MOM-Webhook-Signature",
                &signature(algo, &data, &secret),
            ),
            ("HTTP_X-MOM-Webhook-Timestamp", &timestamp),
        ],
        &delivered().replace('\n', "\r\n"),
    );

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Signature is wrong.".to_owned()
        ),
        test.rejected(&mut request)
    );
}

#[test]
fn testRejectForgedSignatureBeforeParsingThePayload() {
    let test = MailomatRequestParserTest;
    let mut request = test.create_request("1").expect("a request");
    request
        .headers_mut()
        .set(
            b"X-MOM-Webhook-Signature",
            signature("sha256", "forged", "another-secret").as_str(),
            true,
        )
        .expect("set");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Signature is wrong.".to_owned()
        ),
        test.rejected(&mut request)
    );
}
