//! Tests of the Azure request parser.
//!
//! Upstream: none

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::{Error, ExceptionClass, Result};

mod azure_malformed_payload_request_parser_test;
mod azure_request_parser_test;
mod azure_secret_request_parser_test;

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `Request::create($uri, 'POST', [], [], [], ['CONTENT_TYPE' =>
/// 'application/json'], $payload)`.
fn request(uri: &str, payload: &str) -> Result<Request> {
    let mut server = PhpArray::new();
    server.insert("CONTENT_TYPE", Value::from("application/json"));
    Ok(Request::create_with(
        uri,
        Create {
            method: Some(PhpString::from("POST")),
            server,
            content: payload.into(),
            ..Create::default()
        },
    )?)
}

/// The webhook exception `error` is, as `(class, message)`.
fn rejection(error: &Error) -> (Option<ExceptionClass>, String) {
    (
        error.as_webhook().map(symfony_webhook::Exception::class),
        error.message(),
    )
}
