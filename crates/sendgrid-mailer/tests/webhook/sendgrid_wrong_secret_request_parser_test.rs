//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Tests\Webhook\SendgridWrongSecretRequestParserTest.php.
//!
//! Upstream: symfony/sendgrid-mailer Tests/Webhook/SendgridWrongSecretRequestParserTest.php

use php2rs_compatibility_tools::value::clock;
use php2rs_rustfony_sendgrid_mailer::remote_event::SendgridPayloadConverter;
use php2rs_rustfony_sendgrid_mailer::webhook::SendgridRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_webhook::Result;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{AbstractRequestParserTestCase, recorded_fixture};

use super::{EC_SIGNATURE, TIMESTAMP, fixtures, rejected, rejection, request};

struct SendgridWrongSecretRequestParserTest;

impl AbstractRequestParserTestCase for SendgridWrongSecretRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(SendgridRequestParser::new(SendgridPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "incorrect".to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_X-Twilio-Email-Event-Webhook-Signature", EC_SIGNATURE),
                ("HTTP_X-Twilio-Email-Event-Webhook-Timestamp", "1600112502"),
            ],
            payload,
        )
    }
}

/// `getPayloads()` with the `Public key is wrong.` rejection
/// `createRequestParser()` expects (`ClockMock::withClockMock(1600112502)`).
#[rstest]
#[case::batch("batch.json")]
#[case::webhook("webhook.json")]
fn testParse(#[case] name: &str) {
    let _clock = clock::mock(TIMESTAMP);
    let fixture = recorded_fixture(fixtures(), name);

    let error = SendgridWrongSecretRequestParserTest
        .parse(&fixture.payload)
        .expect_err("a RejectWebhookException");

    assert_eq!(rejected("Public key is wrong."), rejection(&error));
}
