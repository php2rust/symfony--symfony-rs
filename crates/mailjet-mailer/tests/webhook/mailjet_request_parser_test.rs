//! Port of Symfony\Component\Mailer\Bridge\Mailjet\Tests\Webhook\MailjetRequestParserTest.php.
//!
//! Upstream: symfony/mailjet-mailer Tests/Webhook/MailjetRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64};
use php2rs_rustfony_mailjet_mailer::remote_event::MailjetPayloadConverter;
use php2rs_rustfony_mailjet_mailer::webhook::MailjetRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::client::{Parsed, RequestParserInterface};
use symfony_webhook::test::{
    AbstractRequestParserTestCase, assert_rejected, equals_recorded, recorded_fixture,
};
use symfony_webhook::{ExceptionClass, Result};

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `'Basic '.base64_encode($credentials)`.
fn basic(credentials: &str) -> String {
    format!("Basic {}", base64::encode(credentials.as_bytes()))
}

/// `Request::create('/', 'POST', [], [], [], $server, $payload)`.
fn request(server: &[(&str, &str)], payload: &str) -> Result<Request> {
    let mut bag = PhpArray::new();
    for (key, value) in server {
        bag.insert(*key, Value::from(*value));
    }
    Ok(Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server: bag,
            content: payload.into(),
            ..Create::default()
        },
    )?)
}

struct MailjetRequestParserTest;

impl AbstractRequestParserTestCase for MailjetRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(MailjetRequestParser::new(MailjetPayloadConverter))
    }

    fn get_secret(&self) -> String {
        ":top-secret".to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        request(
            &[
                ("Content-Type", "application/json"),
                ("HTTP_Authorization", &basic(":top-secret")),
            ],
            payload,
        )
    }
}

/// `getPayloads()`: every fixture of `Fixtures/`.
#[rstest]
#[case::blocked("blocked.json")]
#[case::bounce("bounce.json")]
#[case::click("click.json")]
#[case::open("open.json")]
#[case::sent("sent.json")]
#[case::spam("spam.json")]
#[case::unsub("unsub.json")]
fn testParse(#[case] name: &str) {
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = MailjetRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

/// The rejection of a `sent.json` request with `credentials` (none: no
/// `Authorization` header) when the secret is `:top-secret`.
fn rejected_credentials(credentials: Option<&str>) -> (Option<ExceptionClass>, String) {
    let parser = MailjetRequestParser::new(MailjetPayloadConverter);
    let payload = recorded_fixture(fixtures(), "sent.json").payload;
    let authorization = credentials.map(basic);
    let mut server = vec![("Content-Type", "application/json")];
    if let Some(authorization) = &authorization {
        server.push(("HTTP_Authorization", authorization));
    }
    let mut request = request(&server, &payload).expect("a request");

    let error = parser
        .parse(&mut request, ":top-secret")
        .expect_err("a RejectWebhookException");
    (
        error.as_webhook().map(symfony_webhook::Exception::class),
        error.message(),
    )
}

#[test]
fn testRejectMissingCredentials() {
    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Invalid credentials.".to_owned()
        ),
        rejected_credentials(None)
    );
}

#[test]
fn testRejectWrongSecret() {
    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            "Invalid credentials.".to_owned()
        ),
        rejected_credentials(Some(":wrong-secret"))
    );
}

#[rstest]
#[case::testParseGroupedEvents(&[], &["sent.json", "click.json"])]
#[case::testParseGroupWithASingleEvent(&[], &["open.json"])]
#[case::testUnsupportedEventDoesNotDiscardTheOtherEventsOfTheGroup(
    &[r#"{"event":"unknown"}"#],
    &["bounce.json"]
)]
fn testParseGroup(#[case] first: &[&str], #[case] names: &[&str]) {
    let fixtures: Vec<_> = names
        .iter()
        .map(|name| recorded_fixture(fixtures(), name))
        .collect();
    let payloads: Vec<&str> = first
        .iter()
        .copied()
        .chain(fixtures.iter().map(|fixture| fixture.payload.as_str()))
        .collect();

    let events = MailjetRequestParserTest
        .parse(&format!("[{}]", payloads.join(",")))
        .expect("parsed");

    let Some(Parsed::List(events)) = events else {
        panic!("a list of events, got {events:?}");
    };
    assert_eq!(fixtures.len(), events.len());
    for (fixture, event) in fixtures.iter().zip(events) {
        assert!(equals_recorded(
            &fixture.expected,
            Some(&Parsed::Event(event))
        ));
    }
}

#[test]
fn testGroupWithUnsupportedEventsOnlyIsRejected() {
    assert_rejected(
        MailjetRequestParserTest.parse(r#"[{"event":"unknown"},{"event":"other"}]"#),
        "Unsupported event \"unknown\".",
    );
}

#[rstest]
#[case::empty_list("[]")]
#[case::empty_object("{}")]
#[case::string_event(r#"["sent"]"#)]
#[case::no_event_name(r#"[{"time":1433333949}]"#)]
fn testRejectMalformedPayload(#[case] payload: &str) {
    assert_rejected(
        MailjetRequestParserTest.parse(payload),
        "Payload is malformed.",
    );
}

#[test]
fn testSuccessfulResponseIsA200() {
    assert_eq!(
        200,
        MailjetRequestParserTest
            .create_request_parser()
            .create_successful_response(None)
            .expect("a response")
            .get_status_code()
    );
}
