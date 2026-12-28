//! Port of `Tests/Server/HeaderSignatureConfiguratorTest.php`.
//!
//! Upstream: symfony/webhook Tests/Server/HeaderSignatureConfiguratorTest.php

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_webhook::ExceptionClass;
use php2rs_rustfony_webhook::server::{
    HeaderSignatureConfigurator, RequestConfiguratorInterface, SignatureFormat,
};
use symfony_http_client::http_options::HttpOptions;
use symfony_remote_event::RemoteEvent;

use crate::signatures::{legacy, standard};

const BODY: &str = "{\"foo\":\"bar\"}";
const SECRET: &str = "s3cr3t";

/// The options with the body, and the timestamp header if there is one.
fn options(timestamp: Option<&str>) -> HttpOptions {
    let mut options = HttpOptions::new();
    options.set_body(Value::from(BODY));
    if let Some(timestamp) = timestamp {
        let mut headers = PhpArray::new();
        headers.insert("Webhook-Timestamp", Value::from(timestamp));
        options.set_headers(headers);
    }
    options
}

/// `$options->toArray()['headers']['Webhook-Signature']` once configured.
fn signature(format: SignatureFormat, secret: &str, mut options: HttpOptions) -> Value {
    HeaderSignatureConfigurator::default()
        .with_format(format)
        .configure(
            &RemoteEvent::new("event-name", "event-id", PhpArray::new()),
            secret,
            &mut options,
        )
        .expect("configured");
    match options.to_array().get(&"headers".into()) {
        Some(Value::Array(headers)) => headers
            .get(&"Webhook-Signature".into())
            .cloned()
            .expect("a signature"),
        other => panic!("the headers, got {other:?}"),
    }
}

fn standard_signature(secret: &str) -> String {
    standard(&format!("event-id.1700000000.{BODY}"), secret)
}

#[test]
fn test_legacy_format_by_default() {
    assert_eq!(SignatureFormat::Legacy, SignatureFormat::default());
    assert_eq!(
        Value::from(legacy(&format!("event-nameevent-id{BODY}"), SECRET)),
        signature(SignatureFormat::default(), SECRET, options(None))
    );
}

#[test]
fn test_standard_format() {
    assert_eq!(
        Value::from(standard_signature(SECRET)),
        signature(
            SignatureFormat::Standard,
            SECRET,
            options(Some("1700000000"))
        )
    );
}

#[test]
fn test_standard_format_uses_the_decoded_whsec_secret() {
    let secret = format!("whsec_{}", STANDARD.encode("raw-key-bytes"));

    assert_eq!(
        Value::from(standard_signature("raw-key-bytes")),
        signature(
            SignatureFormat::Standard,
            &secret,
            options(Some("1700000000"))
        )
    );
}

#[test]
fn test_transitional_format_emits_both_space_separated() {
    assert_eq!(
        Value::from(format!(
            "{} {}",
            legacy(&format!("event-nameevent-id{BODY}"), SECRET),
            standard_signature(SECRET)
        )),
        signature(
            SignatureFormat::Transitional,
            SECRET,
            options(Some("1700000000"))
        )
    );
}

#[test]
fn test_standard_format_requires_timestamp_header() {
    let error = HeaderSignatureConfigurator::default()
        .with_format(SignatureFormat::Standard)
        .configure(
            &RemoteEvent::new("event-name", "event-id", PhpArray::new()),
            SECRET,
            &mut options(None),
        )
        .expect_err("a LogicException");

    assert_eq!(
        Some(ExceptionClass::Logic),
        error
            .as_webhook()
            .map(php2rs_rustfony_webhook::Exception::class)
    );
    assert!(
        error
            .message()
            .contains("\"Webhook-Timestamp\" header must be set")
    );
}

#[test]
fn test_the_enum_covers_the_configurable_values() {
    // framework.webhook.signature_format is mapped onto the enum by its value
    assert_eq!(
        ["legacy", "standard", "transitional"],
        SignatureFormat::CASES.map(SignatureFormat::value)
    );
}
