//! Port of Symfony\Component\Mailer\Bridge\Azure\Tests\Webhook\AzureSecretRequestParserTest.php.
//!
//! Upstream: symfony/azure-mailer Tests/Webhook/AzureSecretRequestParserTest.php

use php2rs_rustfony_azure_mailer::remote_event::AzurePayloadConverter;
use php2rs_rustfony_azure_mailer::webhook::AzureRequestParser;
use symfony_webhook::client::{Parsed, RequestParserInterface as _};
use symfony_webhook::test::recorded_fixture;
use symfony_webhook::{Error, ExceptionClass, Result};

use super::{fixtures, rejection, request};

/// `parse(Request::create($uri, ...), $secret)`.
fn parse(uri: &str, payload: &str, secret: &str) -> Result<Option<Parsed>> {
    AzureRequestParser::new(AzurePayloadConverter).parse(&mut request(uri, payload)?, secret)
}

fn invalid_secret() -> (Option<ExceptionClass>, String) {
    (
        Some(ExceptionClass::RejectWebhook),
        "Invalid secret.".to_owned(),
    )
}

#[test]
fn testRequestWithoutTheConfiguredSecretIsRejected() {
    let error = parse("/", "[]", "the-secret").expect_err("a RejectWebhookException");

    assert_eq!(invalid_secret(), rejection(&error));
}

#[test]
fn testAnEmptySecretIsRejected() {
    let error = parse("/", "[]", "").expect_err("an InvalidArgumentException");

    let Error::Bridge { class, .. } = &error else {
        panic!("a mailer exception, got {error:?}");
    };
    assert_eq!(
        "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException",
        class
    );
    assert_eq!("A non-empty secret is required.", error.message());
}

#[test]
fn testRequestWithAWrongSecretIsRejected() {
    let error = parse("/?secret=nope", "[]", "the-secret").expect_err("a RejectWebhookException");

    assert_eq!(invalid_secret(), rejection(&error));
}

#[test]
fn testRequestWithTheConfiguredSecretIsAccepted() {
    let payload = recorded_fixture(fixtures(), "delivery.json").payload;

    let parsed = parse("/?secret=the-secret", &payload, "the-secret").expect("parsed");

    assert!(matches!(parsed, Some(Parsed::List(events)) if events.len() == 1));
}
