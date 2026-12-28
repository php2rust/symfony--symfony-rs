//! Port of Symfony\Component\Mailer\Bridge\Resend\Tests\Webhook\ResendMalformedPayloadRequestParserTest.php
//! (`#[Group('time-sensitive')]`: `ClockMock` is php-value's mocked clock).
//!
//! Upstream: symfony/resend-mailer Tests/Webhook/ResendMalformedPayloadRequestParserTest.php

use php2rs_compatibility_tools::value::clock;
use php2rs_rustfony_resend_mailer::remote_event::ResendPayloadConverter;
use php2rs_rustfony_resend_mailer::webhook::ResendRequestParser;
use symfony_http_foundation::request::Request;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::AbstractRequestParserTestCase;
use symfony_webhook::{ExceptionClass, Result};

use super::resend_request_parser_test::{TIMESTAMP, rejection, request};

struct ResendMalformedPayloadRequestParserTest;

impl AbstractRequestParserTestCase for ResendMalformedPayloadRequestParserTest {
    /// Upstream expects the `RejectWebhookException` here; `testParse`
    /// checks it.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(ResendRequestParser::new(ResendPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "whsec_ESwTAuuIe3yfH4DgdgI+ENsiNzPAGdp+".to_owned()
    }

    /// Upstream also calls `ClockMock::withClockMock(1712569389)` here; the
    /// test holds that mock (a guard) while it parses.
    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_svix-id", "172c41ce-ba6d-4281-8a7a-541faa725748"),
                ("HTTP_svix-timestamp", "1712569389"),
                (
                    "HTTP_svix-signature",
                    "v1,3LK1qunqNcqstAUfpz7z6mR8MmnaY879b8972Avqv3E=",
                ),
            ],
            payload,
        )
    }
}

/// `getPayloads()`: `missing-fields`, `{}`; the parser throws.
#[test]
fn testParse() {
    let _clock = clock::mock(TIMESTAMP);

    let error = ResendMalformedPayloadRequestParserTest
        .parse("{}")
        .expect_err("a RejectWebhookException");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Payload is malformed.".to_owned()
        ),
        rejection(&error)
    );
}
