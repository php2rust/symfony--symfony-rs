//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Tests\Webhook\SendgridUnsignedRequestParserTest.php.
//!
//! Upstream: symfony/sendgrid-mailer Tests/Webhook/SendgridUnsignedRequestParserTest.php

use php2rs_rustfony_sendgrid_mailer::remote_event::SendgridPayloadConverter;
use php2rs_rustfony_sendgrid_mailer::webhook::SendgridRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_webhook::Result;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{AbstractRequestParserTestCase, equals_recorded, recorded_fixture};

use super::{fixtures, request};

struct SendgridUnsignedRequestParserTest;

impl AbstractRequestParserTestCase for SendgridUnsignedRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(SendgridRequestParser::new(SendgridPayloadConverter))
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        request(&[("Content-Type", "application/json")], payload)
    }
}

/// `getPayloads()`: every fixture of `Fixtures/`.
#[rstest]
#[case::batch("batch.json")]
#[case::webhook("webhook.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = SendgridUnsignedRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}
