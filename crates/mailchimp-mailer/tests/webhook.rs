//! Tests of the Mailchimp request parser.
//!
//! Upstream: none

mod mailchimp_malformed_payload_request_parser_test;
mod mailchimp_request_parser_test;
mod mailchimp_signature_request_parser_test;

use std::path::Path;

use php2rs_compatibility_tools::value::json::{JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, json};
use symfony_http_foundation::request::{Create, Request};
use symfony_webhook::test::recorded_fixture;
use symfony_webhook::{Error, ExceptionClass};

/// The recorded `getPayloads()` (scripts/record.sh webhook-fixtures).
pub fn fixtures() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/webhook_fixtures.json"
    ))
}

/// `json_decode($payload, true)`.
pub fn decode(payload: &str) -> Value {
    json::decode_assoc(payload.as_bytes(), 512, false).expect("JSON")
}

/// `json_encode($value, \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE)`.
pub fn encode(value: &Value) -> String {
    json::encode(value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE, 512)
        .expect("encoded")
        .json
        .expect("JSON")
}

/// `json_encode(json_decode(file_get_contents(__DIR__.'/Fixtures/send.json'),
/// true)['mandrill_events'], ...)`.
pub fn send_events() -> String {
    let payload = decode(&recorded_fixture(fixtures(), "send.json").payload);
    encode(symfony_mailer::transport::api_support::get(
        &payload,
        "mandrill_events",
    ))
}

/// `Request::create($uri, 'POST', $parameters, [], [], $server)`.
pub fn request(uri: &str, parameters: PhpArray, server: &[(&str, &str)]) -> Request {
    let mut bag = PhpArray::new();
    for (key, value) in server {
        bag.insert(*key, Value::from(*value));
    }
    Request::create_with(
        uri,
        Create {
            method: Some(PhpString::from("POST")),
            parameters,
            server: bag,
            ..Create::default()
        },
    )
    .expect("a request")
}

/// `['mandrill_events' => $events]`.
pub fn events_parameters(events: Value) -> PhpArray {
    let mut parameters = PhpArray::new();
    parameters.insert("mandrill_events", events);
    parameters
}

/// The webhook exception `error` is, as `(class, message)`.
pub fn rejection(error: &Error) -> (Option<ExceptionClass>, String) {
    (
        error.as_webhook().map(symfony_webhook::Exception::class),
        error.message(),
    )
}

/// What `parse()` throws: a mailer `InvalidArgumentException`'s message.
pub fn invalid_argument(error: &Error) -> String {
    let Error::Bridge { class, .. } = error else {
        panic!("a mailer exception, got {error:?}");
    };
    assert_eq!(
        "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException",
        class
    );
    error.message()
}
