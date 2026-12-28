//! Tests of the Sendgrid request parser, and what they share.
//!
//! Upstream: none

mod sendgrid_missing_signed_request_parser_test;
mod sendgrid_signed_request_parser_test;
mod sendgrid_stale_timestamp_request_parser_test;
mod sendgrid_unsigned_request_parser_test;
mod sendgrid_wrong_secret_request_parser_test;
mod sendgrid_wrong_signature_request_parser_test;

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::{Error, ExceptionClass, Result};

/// The EC P-256 public key of sendgrid-php's tests.
pub const EC_SECRET: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE83T4O/n84iotIvIW4mdBgQ/7dAfSmpqIM8kF9mN1flpVKS3GRqe62gw+2fNNRaINXvVpiglSI8eNEc6wEA3F+g==";

/// The signature of sendgrid-php's tests.
pub const EC_SIGNATURE: &str = "MEUCIGHQVtGj+Y3LkG9fLcxf3qfI10QysgDWmMOVmxG0u6ZUAiEAyBiXDWzM+uOe5W0JuG+luQAbPIqHh89M15TluLtEZtM=";

/// The timestamp of the signed requests.
pub const TIMESTAMP: i64 = 1_600_112_502;

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
pub fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `Request::create('/', 'POST', [], [], [], $server,
/// str_replace("\n", "\r\n", $payload))`.
pub fn request(server: &[(&str, &str)], payload: &str) -> Result<Request> {
    let mut bag = PhpArray::new();
    for (key, value) in server {
        bag.insert(*key, Value::from(*value));
    }
    Ok(Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server: bag,
            content: crlf(payload).as_str().into(),
            ..Create::default()
        },
    )?)
}

/// `str_replace("\n", "\r\n", $payload)`.
pub fn crlf(payload: &str) -> String {
    payload.replace('\n', "\r\n")
}

/// The webhook exception class and message of `error`.
pub fn rejection(error: &Error) -> (Option<ExceptionClass>, String) {
    (
        error.as_webhook().map(symfony_webhook::Exception::class),
        error.message(),
    )
}

/// `RejectWebhookException` with `message`.
pub fn rejected(message: &str) -> (Option<ExceptionClass>, String) {
    (Some(ExceptionClass::RejectWebhook), message.to_owned())
}
