//! Port of Symfony\Component\Mailer\Bridge\Sweego\Tests\Webhook\SweegoWrongSignatureRequestParserTest.php.
//!
//! Upstream: symfony/sweego-mailer Tests/Webhook/SweegoWrongSignatureRequestParserTest.php

use php2rs_compatibility_tools::value::clock;
use php2rs_rustfony_sweego_mailer::remote_event::SweegoPayloadConverter;
use php2rs_rustfony_sweego_mailer::webhook::SweegoRequestParser;
use symfony_http_foundation::request::Request;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{AbstractRequestParserTestCase, recorded_fixture};
use symfony_webhook::{ExceptionClass, Result};

use super::sweego_request_parser_test::{fixtures, request};

struct SweegoWrongSignatureRequestParserTest;

impl AbstractRequestParserTestCase for SweegoWrongSignatureRequestParserTest {
    /// Upstream expects the `RejectWebhookException` here; `testParse`
    /// checks it.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(SweegoRequestParser::new(SweegoPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "GvLY88Uyj70jQm3fUwYyWmAaiz98wWim".to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_webhook-id", "9f26b9d0-13d7-410c-ba04-5019cd30e6d0"),
                ("HTTP_webhook-timestamp", &clock::time().to_string()),
                ("HTTP_webhook-signature", "wrong_signature"),
            ],
            payload,
        )
    }
}

/// `getPayloads()`: `delivered.json` only; the parser throws.
#[test]
fn testParse() {
    let fixture = recorded_fixture(fixtures(), "delivered.json");

    let error = SweegoWrongSignatureRequestParserTest
        .parse(&fixture.payload)
        .expect_err("a RejectWebhookException");

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    assert_eq!("Invalid signature.", error.message());
}
