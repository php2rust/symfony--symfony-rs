//! Port of `Tests/Client/RequestParserTest.php`.
//!
//! Upstream: symfony/webhook Tests/Client/RequestParserTest.php

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_webhook::client::{
    AbstractRequestParser, Parsed, RequestParser, RequestParserInterface,
};
use php2rs_rustfony_webhook::server::SignatureFormat;
use php2rs_rustfony_webhook::{Error, ExceptionClass, Result};
use rstest::rstest;
use symfony_http_foundation::request::{Create, Parameters, Request};
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_remote_event::{Event, RemoteEvent};

use crate::signatures::{clock, legacy, standard};

/// The webhook exception `error` is, as `(class, status code, message)`.
fn rejection(error: &Error) -> (Option<ExceptionClass>, i64, String) {
    let webhook = error.as_webhook();
    (
        webhook.map(php2rs_rustfony_webhook::Exception::class),
        webhook.map_or(0, php2rs_rustfony_webhook::Exception::get_status_code),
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

const SECRET: &str = "s3cr3t";
const NOW: i64 = 1_700_000_000;
const OUTSIDE_WINDOW: &str =
    "The \"Webhook-Timestamp\" HTTP request header is outside the accepted window.";

/// `$this->parser($format, $tolerance)`.
fn parser(format: SignatureFormat) -> RequestParser {
    RequestParser::default()
        .with_format(format)
        .with_clock(clock(NOW))
}

/// `$this->legacy($event, $body)`.
fn legacy_signature(event: &str, body: &str) -> String {
    legacy(&format!("{event}event-id{body}"), SECRET)
}

/// `$this->standard($timestamp, $body)`.
fn standard_signature(timestamp: impl std::fmt::Display, body: &str) -> String {
    standard(&format!("event-id.{timestamp}.{body}"), SECRET)
}

/// `$this->createRequest($body, $headers)`, with the id `event-id`.
fn create_request(
    body: &str,
    signature: &str,
    event: Option<&str>,
    timestamp: Option<&str>,
) -> Request {
    let mut server = PhpArray::new();
    server.insert("CONTENT_TYPE", Value::from("application/json"));
    server.insert("HTTP_WEBHOOK_ID", Value::from("event-id"));
    server.insert("HTTP_WEBHOOK_SIGNATURE", Value::from(signature));
    if let Some(event) = event {
        server.insert("HTTP_WEBHOOK_EVENT", Value::from(event));
    }
    if let Some(timestamp) = timestamp {
        server.insert("HTTP_WEBHOOK_TIMESTAMP", Value::from(timestamp));
    }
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

#[track_caller]
fn parsed(parser: &RequestParser, mut request: Request, secret: &str) -> RemoteEvent {
    match parser.parse(&mut request, secret).expect("the event") {
        Some(Parsed::Event(Event::Remote(event))) => event,
        other => panic!("a RemoteEvent, got {other:?}"),
    }
}

#[track_caller]
fn assert_rejected(parser: &RequestParser, mut request: Request, message: &str) {
    let error = parser
        .parse(&mut request, SECRET)
        .expect_err("a RejectWebhookException");
    assert_eq!(
        (Some(ExceptionClass::RejectWebhook), 406, message.to_owned()),
        rejection(&error)
    );
}

#[test]
fn test_legacy_accepts_its_own_signature() {
    let body = "{\"foo\":\"bar\"}";
    let signature = legacy_signature("event-name", body);
    let request = create_request(body, &signature, Some("event-name"), None);

    let event = parsed(&parser(SignatureFormat::Legacy), request, SECRET);
    assert_eq!("event-name", event.get_name());
}

#[test]
fn test_legacy_rejects_a_wrong_signature() {
    let body = "{\"foo\":\"bar\"}";
    let signature = legacy(&format!("event-nameevent-id{body}"), "wrong-secret");
    let request = create_request(body, &signature, Some("event-name"), None);

    assert_rejected(
        &parser(SignatureFormat::Legacy),
        request,
        "Signature is wrong.",
    );
}

#[test]
fn test_legacy_rejects_a_rewritten_event_header() {
    let body = "{\"foo\":\"bar\"}";
    let signature = legacy_signature("event-name", body);
    let request = create_request(body, &signature, Some("rewritten-name"), None);

    assert_rejected(
        &parser(SignatureFormat::Legacy),
        request,
        "Signature is wrong.",
    );
}

#[test]
fn test_legacy_ignores_a_standard_entry() {
    let body = "{\"type\":\"event-name\"}";
    let signature = standard_signature(NOW, body);
    let request = create_request(body, &signature, Some("event-name"), Some(&NOW.to_string()));

    assert_rejected(
        &parser(SignatureFormat::Legacy),
        request,
        "Signature is wrong.",
    );
}

/// A request with a Standard Webhooks signature made at `timestamp`.
fn standard_request(body: &str, event: Option<&str>, timestamp: &str) -> Request {
    create_request(
        body,
        &standard_signature(timestamp, body),
        event,
        Some(timestamp),
    )
}

#[test]
fn test_standard_reads_the_event_name_from_the_payload() {
    let request = standard_request(
        "{\"type\":\"payment.authorized\",\"amount\":42}",
        None,
        &NOW.to_string(),
    );

    let event = parsed(&parser(SignatureFormat::Standard), request, SECRET);
    assert_eq!("payment.authorized", event.get_name());
    assert_eq!("event-id", event.get_id());
    let mut payload = PhpArray::new();
    payload.insert("type", Value::from("payment.authorized"));
    payload.insert("amount", Value::Int(42));
    assert_eq!(&payload, event.get_payload());
}

#[test]
fn test_standard_rejects_a_payload_without_a_type() {
    assert_rejected(
        &parser(SignatureFormat::Standard),
        standard_request("{\"amount\":42}", None, &NOW.to_string()),
        "The payload is missing the \"type\" key holding the event name.",
    );
}

#[test]
fn test_standard_ignores_an_event_header() {
    let request = standard_request(
        "{\"type\":\"payment.authorized\"}",
        Some("payment.refunded"),
        &NOW.to_string(),
    );

    let event = parsed(&parser(SignatureFormat::Standard), request, SECRET);
    assert_eq!("payment.authorized", event.get_name());
}

#[test]
fn test_standard_rejects_a_replay() {
    assert_rejected(
        &parser(SignatureFormat::Standard),
        standard_request("{\"type\":\"event-name\"}", None, &(NOW - 3600).to_string()),
        OUTSIDE_WINDOW,
    );
}

#[test]
fn test_standard_rejects_a_non_numeric_timestamp() {
    assert_rejected(
        &parser(SignatureFormat::Standard),
        standard_request("{\"type\":\"event-name\"}", None, "not-a-number"),
        OUTSIDE_WINDOW,
    );
}

/// Not in upstream: more digits than an int has, and a lone minus sign.
#[rstest]
#[case("99999999999999999999")]
#[case("-99999999999999999999")]
#[case("-")]
fn standard_rejects_a_timestamp_that_is_no_int(#[case] timestamp: &str) {
    assert_rejected(
        &parser(SignatureFormat::Standard),
        standard_request("{\"type\":\"event-name\"}", None, timestamp),
        OUTSIDE_WINDOW,
    );
}

#[test]
fn test_a_tolerance_of_zero_accepts_any_timestamp() {
    let request = standard_request(
        "{\"type\":\"event-name\"}",
        None,
        &(NOW - 86400).to_string(),
    );

    let parser = parser(SignatureFormat::Standard).with_timestamp_tolerance(0);
    assert_eq!("event-name", parsed(&parser, request, SECRET).get_name());
}

#[test]
fn test_standard_requires_the_timestamp_header() {
    let body = "{\"type\":\"event-name\"}";
    let request = create_request(body, &standard_signature(NOW, body), None, None);

    assert_rejected(
        &parser(SignatureFormat::Standard),
        request,
        "Missing \"Webhook-Timestamp\" HTTP request signature header.",
    );
}

#[test]
fn test_standard_uses_the_decoded_whsec_secret() {
    let secret = format!("whsec_{}", STANDARD.encode("raw-key-bytes"));
    let body = "{\"type\":\"event-name\"}";
    // the peer signs with the decoded bytes, as every Standard Webhooks implementation does
    let signature = standard(&format!("event-id.{NOW}.{body}"), "raw-key-bytes");
    let request = create_request(body, &signature, None, Some(&NOW.to_string()));

    let event = parsed(&parser(SignatureFormat::Standard), request, &secret);
    assert_eq!("event-name", event.get_name());
}

#[test]
fn test_any_of_several_entries_is_enough_during_a_rotation() {
    let body = "{\"type\":\"event-name\"}";
    let stale = standard(&format!("event-id.{NOW}.{body}"), "old-secret");
    let signature = format!("{stale}  {}", standard_signature(NOW, body));
    let request = create_request(body, &signature, None, Some(&NOW.to_string()));

    let event = parsed(&parser(SignatureFormat::Standard), request, SECRET);
    assert_eq!("event-name", event.get_name());
}

#[test]
fn test_transitional_accepts_a_legacy_only_sender() {
    let body = "{\"foo\":\"bar\"}";
    let signature = legacy_signature("event-name", body);
    let request = create_request(body, &signature, Some("event-name"), None);

    let event = parsed(&parser(SignatureFormat::Transitional), request, SECRET);
    assert_eq!("event-name", event.get_name());
}

#[test]
fn test_transitional_accepts_a_standard_only_sender() {
    let request = standard_request("{\"type\":\"event-name\"}", None, &NOW.to_string());

    let event = parsed(&parser(SignatureFormat::Transitional), request, SECRET);
    assert_eq!("event-name", event.get_name());
}

#[test]
fn test_transitional_bounds_replays_whatever_the_entry_order() {
    let body = "{\"type\":\"event-name\"}";
    let timestamp = (NOW - 3600).to_string();
    let legacy = legacy_signature("event-name", body);
    let standard = standard_signature(&timestamp, body);

    for signature in [
        format!("{legacy} {standard}"),
        format!("{standard} {legacy}"),
    ] {
        let request = create_request(body, &signature, Some("event-name"), Some(&timestamp));

        assert_rejected(
            &parser(SignatureFormat::Transitional),
            request,
            OUTSIDE_WINDOW,
        );
    }
}
