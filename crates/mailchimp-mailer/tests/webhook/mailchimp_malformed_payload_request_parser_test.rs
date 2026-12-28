//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Tests\Webhook\MailchimpMalformedPayloadRequestParserTest.php.
//!
//! Upstream: symfony/mailchimp-mailer Tests/Webhook/MailchimpMalformedPayloadRequestParserTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_mailchimp_mailer::remote_event::MailchimpPayloadConverter;
use php2rs_rustfony_mailchimp_mailer::webhook::MailchimpRequestParser;
use symfony_http_foundation::request::Request;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::AbstractRequestParserTestCase;
use symfony_webhook::{ExceptionClass, Result};

use super::{rejection, request};

struct MailchimpMalformedPayloadRequestParserTest;

impl AbstractRequestParserTestCase for MailchimpMalformedPayloadRequestParserTest {
    /// Upstream expects the `RejectWebhookException` here; `testParse`
    /// checks it.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(MailchimpRequestParser::new(MailchimpPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "key-0p6mqbf74lb20gzq9f4dhpn9rg3zyk26".to_owned()
    }

    /// A form request without `mandrill_events`.
    fn create_request(&self, _payload: &str) -> Result<Request> {
        Ok(request(
            "/",
            PhpArray::new(),
            &[("Content-Type", "application/x-www-form-urlencoded")],
        ))
    }
}

/// `getPayloads()`: `no-mandrill-events`, `''`; the parser throws.
#[test]
fn testParse() {
    let error = MailchimpMalformedPayloadRequestParserTest
        .parse("")
        .expect_err("a RejectWebhookException");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Payload malformed.".to_owned()
        ),
        rejection(&error)
    );
}
