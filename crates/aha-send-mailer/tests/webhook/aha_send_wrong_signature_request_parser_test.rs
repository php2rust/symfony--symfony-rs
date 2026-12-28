//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Tests\Webhook\AhaSendWrongSignatureRequestParserTest.php
//! (`#[Group('time-sensitive')]`: `ClockMock` is php-value's mocked clock).
//!
//! Upstream: symfony/aha-send-mailer Tests/Webhook/AhaSendWrongSignatureRequestParserTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64, clock};
use php2rs_rustfony_aha_send_mailer::remote_event::AhaSendPayloadConverter;
use php2rs_rustfony_aha_send_mailer::webhook::AhaSendRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::hash::hash_hmac_binary;
use symfony_webhook::test::AbstractRequestParserTestCase;
use symfony_webhook::{ExceptionClass, Result};

/// `createRequest()`'s `ClockMock::withClockMock(1730057850)`.
const TIMESTAMP: i64 = 1_730_057_850;

const PAYLOAD: &str =
    r#"{"type":"message.delivered","timestamp":"2024-01-01T00:00:00Z","data":{}}"#;

/// The test, for one data set (`$this->dataName()`).
struct AhaSendWrongSignatureRequestParserTest {
    forged: bool,
}

impl AbstractRequestParserTestCase for AhaSendWrongSignatureRequestParserTest {
    /// Upstream expects the `RejectWebhookException` here; `testParse`
    /// checks it.
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(AhaSendRequestParser::new(AhaSendPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "nxLe:L:fZLb7J_Wb3uFeWX/&z4Ed#9&DxPL%Ud&:jhpAW1gLaR%AEFwfKnwp60cC".to_owned()
    }

    /// A forged signature (32 fixed bytes for `random_bytes(32)`), or one
    /// made with `another-secret`.
    fn create_request(&self, payload: &str) -> Result<Request> {
        let signature = if self.forged {
            format!("v1,{}", base64::encode(&[0x5a; 32]))
        } else {
            let hash = hash_hmac_binary(
                "sha256",
                format!("id.1730057850.{payload}").as_bytes(),
                b"another-secret",
            )?;
            format!("v1,{}", base64::encode(&hash))
        };

        let mut server = PhpArray::new();
        server.insert("CONTENT_TYPE", Value::from("application/json"));
        server.insert("HTTP_webhook-id", Value::from("id"));
        server.insert("HTTP_webhook-timestamp", Value::from("1730057850"));
        server.insert("HTTP_webhook-signature", Value::from(signature));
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

/// `getPayloads()`: `forged signature` and `signed with another secret`;
/// the parser throws.
#[rstest]
#[case::forged_signature(true)]
#[case::signed_with_another_secret(false)]
fn testParse(#[case] forged: bool) {
    let _clock = clock::mock(TIMESTAMP);

    let error = AhaSendWrongSignatureRequestParserTest { forged }
        .parse(PAYLOAD)
        .expect_err("a RejectWebhookException");

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class)
    );
    assert_eq!("Invalid signature", error.message());
}
