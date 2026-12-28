//! Port of Symfony\Component\Mailer\Bridge\Sweego\Tests\Webhook\SweegoSignedRequestParserTest.php
//! (`#[Group('time-sensitive')]`: `ClockMock` is php-value's mocked clock).
//!
//! Upstream: symfony/sweego-mailer Tests/Webhook/SweegoSignedRequestParserTest.php

use php2rs_compatibility_tools::value::clock;
use php2rs_rustfony_sweego_mailer::remote_event::SweegoPayloadConverter;
use php2rs_rustfony_sweego_mailer::webhook::SweegoRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, equals_recorded, mock_clock, recorded_fixture,
};
use symfony_webhook::{ExceptionClass, Result};

use super::sweego_request_parser_test::{fixtures, request};

const TIMESTAMP: i64 = 1_723_737_959;

struct SweegoSignedRequestParserTest;

impl AbstractRequestParserTestCase for SweegoSignedRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(SweegoRequestParser::new(SweegoPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "GvLY88Uyj70jQm3fUwYyWmAaiz98wWim".to_owned()
    }

    /// Upstream also calls `ClockMock::withClockMock(1723737959)` here; the
    /// tests hold that mock (a guard) while they parse.
    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_webhook-id", "9f26b9d0-13d7-410c-ba04-5019cd30e6d0"),
                ("HTTP_webhook-timestamp", "1723737959"),
                (
                    "HTTP_webhook-signature",
                    "E1RfmN81xnbXMqDZUD0eJjPQEWmf24ft//gtV29bp18=",
                ),
            ],
            payload,
        )
    }
}

/// `getPayloads()`: `delivered.json` only.
#[test]
fn testParse() {
    let fixture = recorded_fixture(fixtures(), "delivered.json");
    let _clock = clock::mock(TIMESTAMP);

    let parsed = SweegoSignedRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[rstest]
#[case::too_old(301)]
#[case::too_far_in_the_future(-301)]
fn testRejectSignedRequestWithStaleTimestamp(#[case] offset: i64) {
    let test = SweegoSignedRequestParserTest;
    let _created = clock::mock(TIMESTAMP);
    let mut request = test
        .create_request(&recorded_fixture(fixtures(), "delivered.json").payload)
        .expect("a request");
    let _clock = clock::mock(TIMESTAMP + offset);

    let error = test
        .create_request_parser()
        .parse(&mut request, &test.get_secret())
        .expect_err("a RejectWebhookException");

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    assert_eq!(
        "Timestamp is outside the allowed time window.",
        error.message()
    );
}

#[rstest]
#[case::at_the_past_edge(300)]
#[case::at_the_future_edge(-300)]
fn testAcceptSignedRequestWithinTolerance(#[case] offset: i64) {
    let test = SweegoSignedRequestParserTest;
    let _created = clock::mock(TIMESTAMP);
    let mut request = test
        .create_request(&recorded_fixture(fixtures(), "delivered.json").payload)
        .expect("a request");
    let _clock = clock::mock(TIMESTAMP + offset);

    assert!(
        test.create_request_parser()
            .parse(&mut request, &test.get_secret())
            .expect("parsed")
            .is_some()
    );
}

#[test]
fn testTheTimestampIsCheckedAgainstTheGivenClock() {
    let test = SweegoSignedRequestParserTest;
    let mut request = test
        .create_request(&recorded_fixture(fixtures(), "delivered.json").payload)
        .expect("a request");
    let _clock = clock::mock(TIMESTAMP + 86400);

    let parser = SweegoRequestParser::new(SweegoPayloadConverter).with_clock(mock_clock(TIMESTAMP));

    assert!(
        parser
            .parse(&mut request, &test.get_secret())
            .expect("parsed")
            .is_some()
    );
}
