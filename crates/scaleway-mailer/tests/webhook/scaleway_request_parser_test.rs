//! Port of Symfony\Component\Mailer\Bridge\Scaleway\Tests\Webhook\ScalewayRequestParserTest.php.
//!
//! Upstream: symfony/scaleway-mailer Tests/Webhook/ScalewayRequestParserTest.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, Value, clock};
use php2rs_rustfony_scaleway_mailer::remote_event::ScalewayPayloadConverter;
use php2rs_rustfony_scaleway_mailer::webhook::ScalewayRequestParser;
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_webhook::Result;
use symfony_webhook::client::RequestParserInterface;
use symfony_webhook::test::{
    AbstractRequestParserTestCase, equals_recorded, mock_clock, recorded_fixture,
};

use super::support::{
    CERT_URL, NOW, TIMESTAMP, TOPIC_ARN, client, fixture, path, request, sign_envelope,
};

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `$this->createRequest(file_get_contents(__DIR__.'/Fixtures/email_delivered.json'))`.
fn delivered() -> Request {
    ScalewayRequestParserTest
        .create_request(&recorded_fixture(fixtures(), "email_delivered.json").payload)
        .expect("a request")
}

fn parser() -> ScalewayRequestParser {
    ScalewayRequestParser::new(
        ScalewayPayloadConverter,
        Some(client(|_, _| fixture("signing.crt"))),
    )
    .with_trust_chain(path("trust-chain.pem"))
}

struct ScalewayRequestParserTest;

impl AbstractRequestParserTestCase for ScalewayRequestParserTest {
    fn create_request_parser(&self) -> Box<dyn RequestParserInterface> {
        Box::new(parser())
    }

    fn get_secret(&self) -> String {
        TOPIC_ARN.to_owned()
    }

    fn create_request(&self, payload: &str) -> Result<Request> {
        let mut envelope = PhpArray::new();
        for (key, value) in [
            ("Type", "Notification"),
            ("MessageId", "9ae5c56c-6c9c-42e5-b0b1-0fe0f8bbdbf7"),
            ("TopicArn", TOPIC_ARN),
            ("Message", payload),
            ("Timestamp", TIMESTAMP),
            ("SignatureVersion", "2"),
            ("SigningCertURL", CERT_URL),
        ] {
            envelope.insert(key, Value::from(value));
        }
        sign_envelope(
            &mut envelope,
            &["Message", "MessageId", "Timestamp", "TopicArn", "Type"],
            "signing.key",
        );
        Ok(request(&envelope))
    }
}

#[rstest]
#[case::email_blocklisted("email_blocklisted.json")]
#[case::email_deferred("email_deferred.json")]
#[case::email_delivered("email_delivered.json")]
#[case::email_dropped("email_dropped.json")]
#[case::email_mailbox_not_found("email_mailbox_not_found.json")]
#[case::email_queued("email_queued.json")]
#[case::email_spam("email_spam.json")]
fn testParse(#[case] name: &str) {
    let _clock = clock::mock(NOW);
    let fixture = recorded_fixture(fixtures(), name);

    let parsed = ScalewayRequestParserTest
        .parse(&fixture.payload)
        .expect("parsed");

    assert!(equals_recorded(&fixture.expected, parsed.as_ref()));
}

#[rstest]
#[case::too_old(28801)]
#[case::too_far_in_the_future(-28801)]
fn testRejectSignedRequestWithStaleTimestamp(#[case] offset: i64) {
    let mut request = delivered();
    let _clock = clock::mock(NOW + offset);

    let error = parser()
        .parse(&mut request, TOPIC_ARN)
        .expect_err("a RejectWebhookException");

    assert!(error.as_webhook().is_some());
    assert_eq!(
        "Timestamp is outside the allowed time window.",
        error.message()
    );
}

#[rstest]
#[case::at_the_past_edge(28800)]
#[case::at_the_future_edge(-28800)]
fn testAcceptSignedRequestWithinTolerance(#[case] offset: i64) {
    let mut request = delivered();
    let _clock = clock::mock(NOW + offset);

    assert!(
        parser()
            .parse(&mut request, TOPIC_ARN)
            .expect("parsed")
            .is_some()
    );
}

#[test]
fn testTheTimestampIsCheckedAgainstTheGivenClock() {
    let mut request = delivered();
    let _clock = clock::mock(NOW + 86400);

    assert!(
        parser()
            .with_clock(mock_clock(NOW))
            .parse(&mut request, TOPIC_ARN)
            .expect("parsed")
            .is_some()
    );
}
