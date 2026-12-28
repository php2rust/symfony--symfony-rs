//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Tests\Webhook\v2\MailerSendMissingSignatureRequestParserTest.php.
//!
//! Upstream: symfony/mailer-send-mailer Tests/Webhook/v2/MailerSendMissingSignatureRequestParserTest.php

use php2rs_rustfony_mailer_send_mailer::remote_event::MailerSendPayloadConverter;
use php2rs_rustfony_mailer_send_mailer::webhook::MailerSendRequestParser;
use symfony_http_foundation::request::Request;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{AbstractRequestParserTestCase, recorded_fixture};
use symfony_webhook::{ExceptionClass, Result};

use super::mailer_send_request_parser_test::{fixtures, rejection, request};

struct MailerSendMissingSignatureRequestParserTest;

const TEST: MailerSendMissingSignatureRequestParserTest =
    MailerSendMissingSignatureRequestParserTest;

impl AbstractRequestParserTestCase for MailerSendMissingSignatureRequestParserTest {
    /// Upstream expects the `RejectWebhookException` here; `testParse`
    /// checks it.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(MailerSendRequestParser::new(MailerSendPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "PnzMUKGNoNUPwuHj4yythmoI7h6teiC2".to_owned()
    }

    /// No `Signature` header; the payload is upstream's as is.
    fn create_request(&self, payload: &str) -> Result<Request> {
        request(&[("Content-Type", "application/json")], payload)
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
            "Signature is required.".to_owned()
        ),
        rejection(&error)
    );
}
