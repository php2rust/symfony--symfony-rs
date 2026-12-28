//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Tests\Webhook\AhaSendMissingSignatureRequestParserTest.php.
//!
//! Upstream: symfony/aha-send-mailer Tests/Webhook/AhaSendMissingSignatureRequestParserTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_aha_send_mailer::remote_event::AhaSendPayloadConverter;
use php2rs_rustfony_aha_send_mailer::webhook::AhaSendRequestParser;
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::AbstractRequestParserTestCase;
use symfony_webhook::{ExceptionClass, Result};

struct AhaSendMissingSignatureRequestParserTest;

impl AbstractRequestParserTestCase for AhaSendMissingSignatureRequestParserTest {
    /// Upstream expects the `RejectWebhookException` here; `testParse`
    /// checks it.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(AhaSendRequestParser::new(AhaSendPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "nxLe:L:fZLb7J_Wb3uFeWX/&z4Ed#9&DxPL%Ud&:jhpAW1gLaR%AEFwfKnwp60cC".to_owned()
    }

    /// `Request::create('/', 'POST', [], [], [], ['Content-Type' =>
    /// 'application/json'], $payload)`: no signature headers.
    fn create_request(&self, payload: &str) -> Result<Request> {
        let mut server = PhpArray::new();
        server.insert("Content-Type", Value::from("application/json"));
        Ok(Request::create_with(
            "/",
            Create {
                method: Some(PhpString::from("POST")),
                server,
                content: payload.into(),
                ..Create::default()
            },
        )?)
    }
}

/// `getPayloads()`: `unsigned`; the parser throws.
#[test]
fn testParse() {
    let error = AhaSendMissingSignatureRequestParserTest
        .parse(r#"{"type":"message.delivered","timestamp":"2024-01-01T00:00:00Z","data":{}}"#)
        .expect_err("a RejectWebhookException");

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    assert_eq!("Signature is required.", error.message());
}
