//! Port of `Tests/Client/RequestParserTest.php`.
//!
//! Upstream: symfony/webhook Tests/Client/RequestParserTest.php

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value};
use rstest::rstest;
use symfony_http_foundation::request::{Create, Parameters, Request};
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_remote_event::Event;
use symfony_webhook::client::{
    AbstractRequestParser, Parsed, RequestParser, RequestParserInterface,
};
use symfony_webhook::{Error, ExceptionClass, Result};

/// The webhook exception `error` is, as `(class, status code, message)`.
fn rejection(error: &Error) -> (Option<ExceptionClass>, i64, String) {
    let webhook = error.as_webhook();
    (
        webhook.map(symfony_webhook::Exception::class),
        webhook.map_or(0, symfony_webhook::Exception::get_status_code),
        error.message(),
    )
}

/// `'sha256='.hash_hmac('sha256', 'user.created7a6ba3d2'.$body,
/// $signingSecret)` for the requests below, recorded from PHP 8.3 (`php -r`).
fn signature(body: &str, signing_secret: &str) -> &'static str {
    match (body, signing_secret) {
        ("{\"user\":42}", "$ecret") => {
            "sha256=4bc2584aabd6ce62ecb7cfe21081800a03d02582c3159a0a5c1e1c3cf1648510"
        }
        ("1", "not the secret") => {
            "sha256=bd5ad7c5e36023172fe6e38d20d71a4659931a00b7a2680e091675a516b3a637"
        }
        ("1", "$ecret") => {
            "sha256=f966d7f2caa5fdead5656936e46784934c13f58658c29df243faf79b398aef56"
        }
        _ => panic!("no recorded signature for {body:?} and {signing_secret:?}"),
    }
}

#[expect(
    clippy::expect_used,
    reason = "a test helper fails the test that calls it"
)]
fn create_signed_request(body: &str, signing_secret: &str) -> Request {
    let mut server = PhpArray::new();
    server.insert("CONTENT_TYPE", Value::from("application/json"));
    server.insert("HTTP_WEBHOOK_EVENT", Value::from("user.created"));
    server.insert("HTTP_WEBHOOK_ID", Value::from("7a6ba3d2"));
    server.insert(
        "HTTP_WEBHOOK_SIGNATURE",
        Value::from(signature(body, signing_secret)),
    );
    Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server,
            content: body.into(),
            ..Create::default()
        },
    )
    .expect("a request")
}

#[test]
fn test_parse_does_not_match() {
    let mut request = Request::new(Parameters::default()).expect("a request");

    let error = RequestParser::default()
        .parse(&mut request, "$ecret")
        .expect_err("a RejectWebhookException");

    assert_eq!(Some(ExceptionClass::RejectWebhook), rejection(&error).0);
}

/// `new class extends AbstractRequestParser`: a JSON matcher, and a parse
/// that decodes the body.
struct DecodingParser;

impl AbstractRequestParser for DecodingParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(IsJsonRequestMatcher)
    }

    fn do_parse(&self, request: &mut Request, _secret: &str) -> Result<Option<Parsed>> {
        request.to_array()?;

        Ok(None)
    }
}

#[test]
fn test_parse_rejects_a_json_body_that_is_not_an_array() {
    let mut server = PhpArray::new();
    server.insert("CONTENT_TYPE", Value::from("application/json"));
    let mut request = Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server,
            content: "1".into(),
            ..Create::default()
        },
    )
    .expect("a request");

    let error = DecodingParser
        .parse(&mut request, "$ecret")
        .expect_err("a RejectWebhookException");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            406,
            "Request body is malformed.".to_owned()
        ),
        rejection(&error)
    );
}

#[test]
fn test_parse_returns_the_remote_event_of_a_signed_request() {
    let mut request = create_signed_request("{\"user\":42}", "$ecret");

    let event = RequestParser::default()
        .parse(&mut request, "$ecret")
        .expect("the event");

    let mut payload = PhpArray::new();
    payload.insert("user", Value::Int(42));
    let Some(Parsed::Event(Event::Remote(event))) = event else {
        panic!("a RemoteEvent, got {event:?}");
    };
    assert_eq!(
        ("user.created", "7a6ba3d2", &payload),
        (event.get_name(), event.get_id(), event.get_payload())
    );
}

#[rstest]
#[case::forged_signature_before_decoding_the_body("not the secret", "Signature is wrong.")]
#[case::signed_json_body_that_is_not_an_array("$ecret", "Request body is malformed.")]
fn test_parse_rejects(#[case] signing_secret: &str, #[case] expected: &str) {
    let mut request = create_signed_request("1", signing_secret);

    let error = RequestParser::default()
        .parse(&mut request, "$ecret")
        .expect_err("a RejectWebhookException");

    assert_eq!(
        (
            Some(ExceptionClass::RejectWebhook),
            406,
            expected.to_owned()
        ),
        rejection(&error)
    );
}
