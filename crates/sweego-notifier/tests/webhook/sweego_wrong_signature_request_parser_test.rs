//! Port of `SweegoWrongSignatureRequestParserTest`.
//!
//! Upstream: symfony/sweego-notifier Tests/Webhook/SweegoWrongSignatureRequestParserTest.php

use php2rs_compatibility_tools::value::clock;
use php2rs_rustfony_sweego_notifier::webhook::SweegoRequestParser;
use symfony_http_foundation::request::Request;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::AbstractRequestParserTestCase;
use symfony_webhook::{ExceptionClass, Result};

use super::sweego_request_parser_test::{SENT, request};

struct SweegoWrongSignatureRequestParserTest;

impl AbstractRequestParserTestCase for SweegoWrongSignatureRequestParserTest {
    /// Upstream expects the `RejectWebhookException` here; `testParse`
    /// checks it.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(SweegoRequestParser::new())
    }

    fn get_secret(&self) -> String {
        "GvLY88Uyj70jQm3fUwYyWmAaiz98wWim".to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_webhook-id", "a5ccc627-6e43-4012-bb29-f1bfe3a3d13e"),
                ("HTTP_webhook-timestamp", &clock::time().to_string()),
                ("HTTP_webhook-signature", "wrong_signature"),
            ],
            payload,
        )
    }
}

/// `getPayloads()`: `sent.json` only; the parser throws.
#[test]
fn testParse() {
    let error = SweegoWrongSignatureRequestParserTest
        .parse(SENT)
        .unwrap_err();

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    assert_eq!("Invalid signature.", error.message());
}
