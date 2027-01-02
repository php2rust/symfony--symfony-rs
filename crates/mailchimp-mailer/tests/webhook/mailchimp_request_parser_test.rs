//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Tests\Webhook\MailchimpRequestParserTest.php.
//!
//! Upstream: symfony/mailchimp-mailer Tests/Webhook/MailchimpRequestParserTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use php2rs_rustfony_mailchimp_mailer::remote_event::MailchimpPayloadConverter;
use php2rs_rustfony_mailchimp_mailer::webhook::MailchimpRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_mailer::test::api::{array, path};
use symfony_mailer::transport::api_support::{get, text};
use symfony_webhook::Result;
use symfony_webhook::client::{Parsed, RequestParserInterface};
use symfony_webhook::hash::hash_hmac_binary;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, assert_rejected, equals_recorded, event_names, recorded_fixture,
};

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

/// A `RejectWebhookException` with a 200 status code is thrown.
fn assert_answered_with_a_200(parsed: Result<Option<Parsed>>) {
    let error = parsed.expect_err("a RejectWebhookException");
    let error = error.as_webhook().expect("a RejectWebhookException");
    assert_eq!(200, error.get_status_code());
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

    assert_answered_with_a_200(
        parser.parse(&mut request, &MailchimpRequestParserTest.get_secret()),
    );
}

#[test]
fn testSuccessfulResponseIsA200() {
    assert_eq!(
        200,
        MailchimpRequestParserTest
            .create_request_parser()
            .create_successful_response(None)
            .expect("a response")
            .get_status_code()
    );
}

/// `getEvent($fixture)`.
fn event(fixture: &str) -> Value {
    let payload = decode(&recorded_fixture(fixtures(), &format!("{fixture}.json")).payload);
    path(&payload, "mandrill_events.0").clone()
}

/// `[$key => $value] + self::getEvent('opens')`.
fn opens_with(key: &str, value: Value) -> Value {
    let Value::Array(mut event) = event("opens") else {
        panic!("an event");
    };
    event.insert(key, value);
    Value::Array(event)
}

/// `['event' => 'unknown'] + self::getEvent('opens')`.
fn unsupported_event() -> Value {
    opens_with("event", Value::from("unknown"))
}

/// `provideIgnoredEvents()`: 'open with an empty msg'.
fn open_with_an_empty_msg() -> Value {
    opens_with("msg", Value::Array(PhpArray::new()))
}

/// `provideIgnoredEvents()`: 'sync event'.
fn sync_event() -> Value {
    array(r#"{"ts":1365109999,"type":"denylist","action":"add"}"#)
}

/// `$this->createRequestParser()->parse($this->createBatchRequest(...$events),
/// $this->getSecret())`.
fn parse_batch(events: impl IntoIterator<Item = Value>) -> Result<Option<Parsed>> {
    let events = Value::Array(PhpArray::list(events));
    let signed_data = format!("http://localhost/mandrill_events{}", encode(&events));
    let signature = hash_hmac_binary(
        "sha1",
        signed_data.as_bytes(),
        MailchimpRequestParserTest.get_secret().as_bytes(),
    )
    .expect("a signature");
    let mut payload = PhpArray::new();
    payload.insert("mandrill_events", events);
    payload.insert(
        "X-Mandrill-Signature",
        Value::from(base64::encode(&signature)),
    );
    MailchimpRequestParserTest.parse(&encode(&Value::Array(payload)))
}

/// `provideUnusableEvents()`.
#[rstest]
#[case::open_with_an_empty_msg(open_with_an_empty_msg())]
#[case::sync_event(sync_event())]
#[case::unsupported_event(unsupported_event())]
fn testUnusableEventDoesNotDiscardTheOtherEventsOfTheBatch(#[case] unusable: Value) {
    let events = parse_batch([
        unusable.clone(),
        event("delivered"),
        unusable,
        event("opens"),
    ])
    .expect("parsed");

    assert_eq!(vec!["delivered", "open"], event_names(events.as_ref()));
}

/// `provideIgnoredEvents()`.
#[rstest]
#[case::open_with_an_empty_msg(open_with_an_empty_msg())]
#[case::sync_event(sync_event())]
fn testBatchWithIgnoredEventsOnlyIsAnsweredWithA200(#[case] ignored: Value) {
    assert_answered_with_a_200(parse_batch([ignored.clone(), ignored]));
}

#[test]
fn testBatchWithUnsupportedEventsOnlyIsRejected() {
    assert_rejected(
        parse_batch([unsupported_event()]),
        "Unsupported event \"unknown\".",
    );
}
