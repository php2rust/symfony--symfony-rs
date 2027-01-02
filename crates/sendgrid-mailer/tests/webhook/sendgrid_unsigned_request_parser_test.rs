//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Tests\Webhook\SendgridUnsignedRequestParserTest.php.
//!
//! Upstream: symfony/sendgrid-mailer Tests/Webhook/SendgridUnsignedRequestParserTest.php

use php2rs_rustfony_sendgrid_mailer::remote_event::SendgridPayloadConverter;
use php2rs_rustfony_sendgrid_mailer::webhook::SendgridRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_webhook::Result;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, assert_rejected, equals_recorded, event_names, recorded_fixture,
};

use super::{fixtures, request};

struct SendgridUnsignedRequestParserTest;

impl AbstractRequestParserTestCase for SendgridUnsignedRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(SendgridRequestParser::new(SendgridPayloadConverter))
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        request(&[("Content-Type", "application/json")], payload)
    }
}

/// `getPayloads()`: every fixture of `Fixtures/`.
#[rstest]
#[case::batch("batch.json")]
#[case::webhook("webhook.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = SendgridUnsignedRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

/// `createBatchRequest(...$events)`: its payload.
fn batch(events: &[&str]) -> String {
    let events: Vec<String> = events
        .iter()
        .map(|event| {
            format!(
                r#"{{"email":"hello@world.com","event":"{event}","sg_event_id":"event-id","sg_message_id":"message-id","timestamp":1600112492}}"#
            )
        })
        .collect();
    format!("[{}]", events.join(","))
}

#[test]
fn testUnsupportedEventDoesNotDiscardTheOtherEventsOfTheBatch() {
    let events = SendgridUnsignedRequestParserTest
        .parse(&batch(&["group_unsubscribe", "delivered", "open"]))
        .expect("parsed");

    assert_eq!(vec!["delivered", "open"], event_names(events.as_ref()));
}

#[test]
fn testBatchWithUnsupportedEventsOnly() {
    assert_rejected(
        SendgridUnsignedRequestParserTest
            .parse(&batch(&["group_unsubscribe", "group_resubscribe"])),
        "Unsupported event \"group_unsubscribe\".",
    );
}
