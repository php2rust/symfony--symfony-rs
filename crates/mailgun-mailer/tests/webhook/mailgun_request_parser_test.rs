//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Tests\Webhook\MailgunRequestParserTest.php
//! (`ClockMock` is php-value's mocked clock).
//!
//! Upstream: symfony/mailgun-mailer Tests/Webhook/MailgunRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, clock, json, ops};
use php2rs_rustfony_mailgun_mailer::remote_event::MailgunPayloadConverter;
use php2rs_rustfony_mailgun_mailer::webhook::MailgunRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_mailer::test::api::get;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, equals_recorded, mock_clock, recorded_fixture,
};
use symfony_webhook::{Error, ExceptionClass, Result};

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `Fixtures/delivered_messages.json`.
fn delivered_messages() -> String {
    recorded_fixture(fixtures(), "delivered_messages.json").payload
}

/// `$request->toArray()['signature']['timestamp'] ?? 0`, as the int
/// `ClockMock::withClockMock()` takes.
fn timestamp(payload: &str) -> i64 {
    let content = json::decode_assoc(payload.as_bytes(), 512, false).unwrap_or(Value::Null);
    ops::to_int(get(get(&content, "signature"), "timestamp"))
}

/// The class of the webhook exception `error` is.
fn class(error: &Error) -> Option<ExceptionClass> {
    error.as_webhook().map(symfony_webhook::Exception::class)
}

struct MailgunRequestParserTest;

impl AbstractRequestParserTestCase for MailgunRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(MailgunRequestParser::new(MailgunPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "key-0p6mqbf74lb20gzq9f4dhpn9rg3zyk26".to_owned()
    }

    /// `parent::createRequest($payload)`. Upstream also calls
    /// `ClockMock::withClockMock()` with the payload's timestamp here; the
    /// tests hold that mock (a guard) while they parse.
    fn create_request(&self, payload: &str) -> Result<Request> {
        let mut server = PhpArray::new();
        server.insert("Content-Type", Value::from("application/json"));
        Ok(Request::create_with(
            "/",
            Create {
                method: Some(PhpString::from("POST")),
                server,
                content: payload.into(),
                ..Create::default()
            },
        )?)
    }
}

impl MailgunRequestParserTest {
    /// `parse($this->createRequest($payload), $this->getSecret())`, with
    /// the clock at the payload's timestamp plus `offset`.
    fn parse_at(
        &self,
        payload: &str,
        offset: i64,
    ) -> Result<Option<symfony_webhook::client::Parsed>> {
        let mut request = self.create_request(payload)?;
        let _clock = clock::mock(timestamp(payload) + offset);
        self.create_request_parser()
            .parse(&mut request, &self.get_secret())
    }
}

/// `getPayloads()`: every fixture of `Fixtures/`.
#[rstest]
#[case::accepted("accepted.json")]
#[case::clicks("clicks.json")]
#[case::delivered_messages("delivered_messages.json")]
#[case::opens("opens.json")]
#[case::permanent_failure("permanent_failure.json")]
#[case::permanent_failure_no_description("permanent_failure_no_description.json")]
#[case::spam_complaints("spam_complaints.json")]
#[case::suppression_failure("suppression_failure.json")]
#[case::temporary_failure("temporary_failure.json")]
#[case::unsubscribes("unsubscribes.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);
    let _clock = clock::mock(timestamp(&fixture.payload));

    let parsed = MailgunRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[rstest]
#[case::too_old(301)]
#[case::too_far_in_the_future(-301)]
fn testRejectSignedRequestWithStaleTimestamp(#[case] offset: i64) {
    let error = MailgunRequestParserTest
        .parse_at(&delivered_messages(), offset)
        .expect_err("a RejectWebhookException");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Timestamp is outside the allowed time window.".to_owned()
        ),
        (class(&error), error.message())
    );
}

#[rstest]
#[case::at_the_past_edge(300)]
#[case::at_the_future_edge(-300)]
fn testAcceptSignedRequestWithinTolerance(#[case] offset: i64) {
    assert!(
        MailgunRequestParserTest
            .parse_at(&delivered_messages(), offset)
            .expect("parsed")
            .is_some()
    );
}

#[test]
fn testWrongSignatureIsRejected() {
    let payload = r#"{"signature":{"timestamp":"1","token":"token","signature":"wrong"},"event-data":{"event":"delivered"}}"#;

    let error = MailgunRequestParserTest
        .parse_at(payload, 0)
        .expect_err("a RejectWebhookException");

    assert_eq!(Some(ExceptionClass::RejectWebhook), class(&error));
}

/// Upstream's `ClockMock::withClockMock()` takes the array timestamp of
/// the `array_timestamp` case as is; the clock is at 0 here.
#[rstest]
#[case::int_signature(r#"{"signature":{"timestamp":"1","token":"token","signature":123},"event-data":{"event":"delivered"}}"#)]
#[case::array_signature(r#"{"signature":{"timestamp":"1","token":"token","signature":["wrong"]},"event-data":{"event":"delivered"}}"#)]
#[case::array_timestamp(r#"{"signature":{"timestamp":["1"],"token":"token","signature":"wrong"},"event-data":{"event":"delivered"}}"#)]
#[case::array_token(r#"{"signature":{"timestamp":"1","token":["token"],"signature":"wrong"},"event-data":{"event":"delivered"}}"#)]
fn testNonStringSignatureFieldsAreRejected(#[case] payload: &str) {
    let error = MailgunRequestParserTest
        .parse_at(payload, 0)
        .expect_err("a RejectWebhookException");

    assert_eq!(Some(ExceptionClass::RejectWebhook), class(&error));
}

#[test]
fn testMalformedPayloadIsRejected() {
    let error = MailgunRequestParserTest
        .parse_at(r#"{"event-data": {}}"#, 0)
        .expect_err("a RejectWebhookException");

    assert_eq!(Some(ExceptionClass::RejectWebhook), class(&error));
}

#[test]
fn testTheTimestampIsCheckedAgainstTheGivenClock() {
    let test = MailgunRequestParserTest;
    let payload = recorded_fixture(fixtures(), "delivered_messages.json").payload;
    let mut request = test.create_request(&payload).expect("a request");
    let sent = timestamp(&payload);
    let _clock = clock::mock(sent + 86400);

    let parser = MailgunRequestParser::new(MailgunPayloadConverter).with_clock(mock_clock(sent));

    assert!(
        parser
            .parse(&mut request, &test.get_secret())
            .expect("parsed")
            .is_some()
    );
}

#[test]
fn testSuccessfulResponseIsA200() {
    assert_eq!(
        200,
        MailgunRequestParserTest
            .create_request_parser()
            .create_successful_response(None)
            .expect("a response")
            .get_status_code()
    );
}
