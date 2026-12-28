//! Port of Symfony\Component\Mailer\Bridge\Azure\Tests\Webhook\AzureRequestParserTest.php.
//!
//! Upstream: symfony/azure-mailer Tests/Webhook/AzureRequestParserTest.php

use php2rs_rustfony_azure_mailer::remote_event::AzurePayloadConverter;
use php2rs_rustfony_azure_mailer::webhook::AzureRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_webhook::Result;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{AbstractRequestParserTestCase, equals_recorded, recorded_fixture};

use super::{fixtures, request};

struct AzureRequestParserTest;

impl AbstractRequestParserTestCase for AzureRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(AzureRequestParser::new(AzurePayloadConverter))
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        request("/?secret=the-webhook-secret", payload)
    }

    fn get_secret(&self) -> String {
        "the-webhook-secret".to_owned()
    }
}

/// `getPayloads()`: every fixture of `Fixtures/`.
#[rstest]
#[case::batch("batch.json")]
#[case::bounce("bounce.json")]
#[case::click("click.json")]
#[case::delivery("delivery.json")]
#[case::expanded("expanded.json")]
#[case::open("open.json")]
#[case::suppressed("suppressed.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = AzureRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}
