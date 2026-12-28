//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Tests\Webhook\SendgridMissingSignedRequestParserTest.php.
//!
//! Upstream: symfony/sendgrid-mailer Tests/Webhook/SendgridMissingSignedRequestParserTest.php

use php2rs_rustfony_sendgrid_mailer::remote_event::SendgridPayloadConverter;
use php2rs_rustfony_sendgrid_mailer::webhook::SendgridRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_webhook::Result;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{AbstractRequestParserTestCase, recorded_fixture};

use super::{EC_SECRET, fixtures, rejected, rejection, request};

struct SendgridMissingSignedRequestParserTest;

impl AbstractRequestParserTestCase for SendgridMissingSignedRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(SendgridRequestParser::new(SendgridPayloadConverter))
    }

    fn get_secret(&self) -> String {
        EC_SECRET.to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        request(&[("Content-Type", "application/json")], payload)
    }
}

/// `getPayloads()` with the `Signature is required.` rejection
/// `createRequestParser()` expects.
#[rstest]
#[case::batch("batch.json")]
#[case::webhook("webhook.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let error = SendgridMissingSignedRequestParserTest
        .parse(&fixture.payload)
        .expect_err("a RejectWebhookException");

    assert_eq!(rejected("Signature is required."), rejection(&error));
}
