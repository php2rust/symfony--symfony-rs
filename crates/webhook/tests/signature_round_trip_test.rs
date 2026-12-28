//! Port of `Tests/SignatureRoundTripTest.php`: sends through the
//! configurators `Transport` chains, then parses the result back.
//!
//! Upstream: symfony/webhook Tests/SignatureRoundTripTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, ops};
use php2rs_rustfony_webhook::client::{Parsed, RequestParser, RequestParserInterface};
use php2rs_rustfony_webhook::server::{
    HeaderSignatureConfigurator, HeadersConfigurator, JsonBodyConfigurator,
    NativeJsonPayloadSerializer, RequestConfiguratorInterface, SignatureFormat,
};
use php2rs_rustfony_webhook::{ExceptionClass, Result};
use rstest::rstest;
use symfony_http_client::http_options::HttpOptions;
use symfony_http_foundation::request::{Content, Create, Request};
use symfony_remote_event::{Event, RemoteEvent};

use crate::signatures::clock;

const SECRET: &str = "s3cr3t";
const SENT_AT: i64 = 1_700_000_000;

/// The request headers, and the body.
struct Sent {
    headers: PhpArray,
    body: PhpString,
}

fn event(name: &str, payload: &[(&str, Value)]) -> RemoteEvent {
    RemoteEvent::new(name, "event-id", payload.iter().cloned().collect())
}

fn send(event: &RemoteEvent, format: SignatureFormat, sent_at: i64) -> Sent {
    let mut options = HttpOptions::new();
    let configurators: [Box<dyn RequestConfiguratorInterface>; 3] = [
        Box::new(
            HeadersConfigurator::default()
                .with_clock(clock(sent_at))
                .with_format(format),
        ),
        Box::new(
            JsonBodyConfigurator::new(Arc::new(NativeJsonPayloadSerializer)).with_format(format),
        ),
        Box::new(HeaderSignatureConfigurator::default().with_format(format)),
    ];
    for configurator in configurators {
        configurator
            .configure(event, SECRET, &mut options)
            .expect("configured");
    }

    let options = options.to_array();
    let (Some(Value::Array(headers)), Some(Value::String(body))) =
        (options.get(&"headers".into()), options.get(&"body".into()))
    else {
        panic!("headers and a body");
    };
    Sent {
        headers: headers.clone(),
        body: body.clone(),
    }
}

fn parse(sent: &Sent, format: SignatureFormat, now: i64) -> Result<RemoteEvent> {
    let mut server = PhpArray::new();
    server.insert("CONTENT_TYPE", Value::from("application/json"));
    for (name, value) in &sent.headers {
        let name = String::from_utf8_lossy(&name.bytes())
            .replace('-', "_")
            .to_uppercase();
        server.insert(
            format!("HTTP_{name}"),
            Value::String(ops::to_string(value).expect("a string")),
        );
    }
    let mut request = Request::create_with(
        "/",
        Create {
            method: Some(PhpString::from("POST")),
            server,
            content: Content::String(sent.body.clone()),
            ..Create::default()
        },
    )?;

    let parser = RequestParser::default()
        .with_format(format)
        .with_clock(clock(now));
    match parser.parse(&mut request, SECRET)? {
        Some(Parsed::Event(Event::Remote(event))) => Ok(event),
        other => panic!("a RemoteEvent, got {other:?}"),
    }
}

#[track_caller]
fn assert_rejected(result: Result<RemoteEvent>, message: &str) {
    let error = result.expect_err("a RejectWebhookException");
    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error
            .as_webhook()
            .map(php2rs_rustfony_webhook::Exception::class)
    );
    assert_eq!(message, error.message());
}

#[rstest]
#[case::legacy(SignatureFormat::Legacy)]
#[case::standard(SignatureFormat::Standard)]
#[case::transitional(SignatureFormat::Transitional)]
fn test_a_request_parses_back_to_the_event_it_was_sent_for(#[case] format: SignatureFormat) {
    let event = event("payment.authorized", &[("amount", 42.into())]);

    let parsed = parse(&send(&event, format, SENT_AT), format, SENT_AT).expect("the event");

    assert_eq!("payment.authorized", parsed.get_name());
    assert_eq!("event-id", parsed.get_id());
    assert_eq!(
        Some(&Value::Int(42)),
        parsed.get_payload().get(&"amount".into())
    );
}

#[rstest]
#[case::legacy(SignatureFormat::Legacy)]
#[case::standard(SignatureFormat::Standard)]
#[case::transitional(SignatureFormat::Transitional)]
fn test_a_request_keeps_the_event_name_when_the_payload_has_a_type_key(
    #[case] format: SignatureFormat,
) {
    let event = event(
        "customer.updated",
        &[("name", "Alice".into()), ("type", "invoice.paid".into())],
    );

    let parsed = parse(&send(&event, format, SENT_AT), format, SENT_AT).expect("the event");

    assert_eq!("customer.updated", parsed.get_name());
}

#[rstest]
#[case::standard(SignatureFormat::Standard)]
#[case::transitional(SignatureFormat::Transitional)]
fn test_a_replay_is_rejected(#[case] format: SignatureFormat) {
    let event = event("payment.authorized", &[("amount", 42.into())]);
    let sent = send(&event, format, SENT_AT - 3600);

    assert_rejected(
        parse(&sent, format, SENT_AT),
        "The \"Webhook-Timestamp\" HTTP request header is outside the accepted window.",
    );
}

#[rstest]
#[case::legacy(SignatureFormat::Legacy)]
#[case::transitional(SignatureFormat::Transitional)]
fn test_a_rewritten_event_header_is_rejected(#[case] format: SignatureFormat) {
    let event = event("payment.authorized", &[("amount", 42.into())]);
    let mut sent = send(&event, format, SENT_AT);
    sent.headers
        .insert("Webhook-Event", Value::from("payment.refunded"));

    let parsed = parse(&sent, format, SENT_AT);

    if SignatureFormat::Transitional == format {
        // the Standard Webhooks entry still verifies, and it does not read that header at all
        assert_eq!("payment.authorized", parsed.expect("the event").get_name());

        return;
    }

    assert_rejected(parsed, "Signature is wrong.");
}

#[test]
fn test_the_event_name_is_not_sent_as_an_unsigned_header_in_standard_format() {
    let sent = send(
        &event("payment.authorized", &[]),
        SignatureFormat::Standard,
        SENT_AT,
    );

    assert_eq!(None, sent.headers.get(&"Webhook-Event".into()));
    assert_eq!(
        PhpString::from("{\"type\":\"payment.authorized\"}"),
        sent.body
    );
}
