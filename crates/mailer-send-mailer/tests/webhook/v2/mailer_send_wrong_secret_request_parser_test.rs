//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Tests\Webhook\v2\MailerSendWrongSecretRequestParserTest.php.
//!
//! Upstream: symfony/mailer-send-mailer Tests/Webhook/v2/MailerSendWrongSecretRequestParserTest.php

use php2rs_rustfony_mailer_send_mailer::remote_event::MailerSendPayloadConverter;
use php2rs_rustfony_mailer_send_mailer::webhook::MailerSendRequestParser;
use symfony_http_foundation::request::Request;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{AbstractRequestParserTestCase, recorded_fixture};
use symfony_webhook::{ExceptionClass, Result};

use super::mailer_send_request_parser_test::{fixtures, rejection, request};

struct MailerSendWrongSecretRequestParserTest;

const TEST: MailerSendWrongSecretRequestParserTest = MailerSendWrongSecretRequestParserTest;

impl AbstractRequestParserTestCase for MailerSendWrongSecretRequestParserTest {
    /// Upstream expects the `RejectWebhookException` here; `testParse`
    /// checks it.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(MailerSendRequestParser::new(MailerSendPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "wrong_secret".to_owned()
    }

    /// The content is `str_replace("\n", '', $payload)`, signed upstream.
    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                (
                    "HTTP_Signature",
                    "213b4053b0e3d44466eb39970f24f15cb178750d55c0ccd4c2e898d69b0f820d",
                ),
            ],
            &payload.replace('\n', ""),
        )
    }
}

/// `getPayloads()`: `sent.json` only.
#[test]
fn testParse() {
    let fixture = recorded_fixture(fixtures(), "sent.json");

    let error = TEST
        .parse(&fixture.payload)
        .expect_err("a RejectWebhookException");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Signature is wrong.".to_owned()
        ),
        rejection(&error)
    );
}
