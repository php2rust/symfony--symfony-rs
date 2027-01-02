//! Port of Symfony\Component\Mailer\Bridge\Resend\Tests\Webhook\ResendRequestParserTest.php
//! (`#[Group('time-sensitive')]`: `ClockMock` is php-value's mocked clock).
//!
//! Upstream: symfony/resend-mailer Tests/Webhook/ResendRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, clock};
use php2rs_rustfony_resend_mailer::remote_event::ResendPayloadConverter;
use php2rs_rustfony_resend_mailer::webhook::ResendRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, equals_recorded, mock_clock, recorded_fixture,
};
use symfony_webhook::{Error, ExceptionClass, Result};

/// `createRequest()`'s `ClockMock::withClockMock(1712569389)`.
pub const TIMESTAMP: i64 = 1_712_569_389;

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `Fixtures/sent.json`.
fn sent() -> String {
    recorded_fixture(fixtures(), "sent.json").payload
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

struct ResendRequestParserTest;

impl AbstractRequestParserTestCase for ResendRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(ResendRequestParser::new(ResendPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "whsec_ESwTAuuIe3yfH4DgdgI+ENsiNzPAGdp+".to_owned()
    }

    /// Upstream also calls `ClockMock::withClockMock(1712569389)` here; the
    /// tests hold that mock (a guard) while they parse.
    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_svix-id", "172c41ce-ba6d-4281-8a7a-541faa725748"),
                ("HTTP_svix-timestamp", "1712569389"),
                (
                    "HTTP_svix-signature",
                    "v1,4wjuRp64yC/2itgCQwl2xPePVwSPTdPbXLIY6IxGLTA=",
                ),
            ],
            &payload.replace('\n', "\r\n"),
        )
    }
}

impl ResendRequestParserTest {
    fn rejected(&self, request: &mut Request) -> (Option<ExceptionClass>, String) {
        rejection(
            &self
                .create_request_parser()
                .parse(request, &self.get_secret())
                .expect_err("a RejectWebhookException"),
        )
    }
}

/// `getPayloads()`: the recorded fixtures (`sent.json`).
#[test]
fn testParse() {
    let fixture = recorded_fixture(fixtures(), "sent.json");
    let _clock = clock::mock(TIMESTAMP);

    let parsed = ResendRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[rstest]
#[case::too_old(301)]
#[case::too_far_in_the_future(-301)]
fn testRejectSignedRequestWithStaleTimestamp(#[case] offset: i64) {
    let test = ResendRequestParserTest;
    let _created = clock::mock(TIMESTAMP);
    let mut request = test.create_request(&sent()).expect("a request");
    let _clock = clock::mock(TIMESTAMP + offset);

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Timestamp is outside the allowed time window.".to_owned()
        ),
        test.rejected(&mut request)
    );
}

#[rstest]
#[case::at_the_past_edge(300)]
#[case::at_the_future_edge(-300)]
fn testAcceptSignedRequestWithinTolerance(#[case] offset: i64) {
    let test = ResendRequestParserTest;
    let _created = clock::mock(TIMESTAMP);
    let mut request = test.create_request(&sent()).expect("a request");
    let _clock = clock::mock(TIMESTAMP + offset);

    assert!(
        test.create_request_parser()
            .parse(&mut request, &test.get_secret())
            .expect("parsed")
            .is_some()
    );
}

#[rstest]
#[case::forged("v1,AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=")]
#[case::empty("")]
#[case::no_version("4wjuRp64yC/2itgCQwl2xPePVwSPTdPbXLIY6IxGLTA=")]
#[case::version_only("v1")]
#[case::unknown_version("v2,4wjuRp64yC/2itgCQwl2xPePVwSPTdPbXLIY6IxGLTA=")]
fn testRejectsInvalidSignatureHeader(#[case] signature: &str) {
    let test = ResendRequestParserTest;
    let _clock = clock::mock(TIMESTAMP);
    let mut request = test.create_request(&sent()).expect("a request");
    request
        .headers_mut()
        .set(b"svix-signature", signature, true)
        .expect("set");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "No signatures found matching the expected signature.".to_owned()
        ),
        test.rejected(&mut request)
    );
}

#[test]
fn testRejectsMissingSignatureHeader() {
    let test = ResendRequestParserTest;
    let _clock = clock::mock(TIMESTAMP);
    let mut request = test.create_request(&sent()).expect("a request");
    request.headers_mut().remove("svix-signature");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Request does not match.".to_owned()
        ),
        test.rejected(&mut request)
    );
}

#[test]
fn testRejectForgedSignatureBeforeParsingThePayload() {
    let test = ResendRequestParserTest;
    let _clock = clock::mock(TIMESTAMP);
    let mut request = test.create_request("1").expect("a request");
    request
        .headers_mut()
        .set(
            b"svix-signature",
            "v1,AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            true,
        )
        .expect("set");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "No signatures found matching the expected signature.".to_owned()
        ),
        test.rejected(&mut request)
    );
}

#[test]
fn testTheTimestampIsCheckedAgainstTheGivenClock() {
    let test = ResendRequestParserTest;
    let mut request = test.create_request(&sent()).expect("a request");
    let _clock = clock::mock(TIMESTAMP + 86400);

    let parser = ResendRequestParser::new(ResendPayloadConverter).with_clock(mock_clock(TIMESTAMP));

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
        ResendRequestParserTest
            .create_request_parser()
            .create_successful_response(None)
            .expect("a response")
            .get_status_code()
    );
}
