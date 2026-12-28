//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Tests\Webhook\MailchimpRequestParserTest.php.
//!
//! Upstream: symfony/mailchimp-mailer Tests/Webhook/MailchimpRequestParserTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_mailchimp_mailer::remote_event::MailchimpPayloadConverter;
use php2rs_rustfony_mailchimp_mailer::webhook::MailchimpRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_mailer::transport::api_support::{get, text};
use symfony_webhook::Result;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{AbstractRequestParserTestCase, equals_recorded, recorded_fixture};

use super::{decode, encode, events_parameters, fixtures, request};

struct MailchimpRequestParserTest;

impl AbstractRequestParserTestCase for MailchimpRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(MailchimpRequestParser::new(MailchimpPayloadConverter))
    }

    fn get_secret(&self) -> String {
        "key-0p6mqbf74lb20gzq9f4dhpn9rg3zyk26".to_owned()
    }

    /// The fixture's `mandrill_events` as the form field, and its
    /// `X-Mandrill-Signature` as the header.
    fn create_request(&self, payload: &str) -> Result<Request> {
        let decoded_payload = decode(payload);
        let mandrill_signature = text(get(&decoded_payload, "X-Mandrill-Signature"));
        let form_data = events_parameters(Value::from(encode(get(
            &decoded_payload,
            "mandrill_events",
        ))));

        let mut request = request(
            "/",
            form_data,
            &[("Content-Type", "application/x-www-form-urlencoded")],
        );
        request
            .headers_mut()
            .set(b"X-Mandrill-Signature", mandrill_signature.as_str(), true)?;

        Ok(request)
    }
}

/// `getPayloads()`: the recorded fixtures.
#[rstest]
#[case::batch("batch.json")]
#[case::click("click.json")]
#[case::deferral("deferral.json")]
#[case::delivered("delivered.json")]
#[case::hard_bounce("hard_bounce.json")]
#[case::opens("opens.json")]
#[case::reject("reject.json")]
#[case::send("send.json")]
#[case::soft_bounce("soft_bounce.json")]
#[case::spam("spam.json")]
#[case::unsub("unsub.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = MailchimpRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[test]
fn testEmptyWebhookCheck() {
    let mut request = request(
        "/",
        events_parameters(Value::from("[]")),
        &[("Content-Type", "application/x-www-form-urlencoded")],
    );
    // Mailchimp signs empty-check requests with the literal secret 'test-webhook'
    request
        .headers_mut()
        .set(
            b"X-Mandrill-Signature",
            "QANhYzyeonX51wyzKImgnLZ27CE=",
            true,
        )
        .expect("set");

    let parser = MailchimpRequestParserTest.create_request_parser();

    assert!(
        parser
            .parse(&mut request, &MailchimpRequestParserTest.get_secret())
            .expect("parsed")
            .is_none()
    );
}
