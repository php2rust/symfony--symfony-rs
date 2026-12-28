//! Port of `Tests/Test/RequestFactoryTest.php`.
//!
//! Upstream: symfony/webhook Tests/Test/RequestFactoryTest.php

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_webhook::ExceptionClass;
use php2rs_rustfony_webhook::client::{Parsed, RequestParser, RequestParserInterface};
use php2rs_rustfony_webhook::server::SignatureFormat;
use php2rs_rustfony_webhook::test::RequestFactory;
use rstest::rstest;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_remote_event::Event;

use crate::signatures::clock;

const SECRET: &str = "whsec_c2hvd2Nhc2UtcGF5bWVudHMtd2ViaG9vaw==";
const NOW: i64 = 1_700_000_000;

fn payload(entries: &[(&str, Value)]) -> PhpArray {
    entries.iter().cloned().collect()
}

fn payments() -> RequestFactory {
    RequestFactory::new([("payments", SECRET)])
}

fn content(factory: &RequestFactory, entries: &[(&str, Value)]) -> PhpString {
    let mut request = factory
        .create_request("/", "payments", "payment.succeeded", payload(entries), None)
        .expect("a request");
    match request.get_content(false).expect("the content") {
        ContentValue::String(content) => content,
        ContentValue::Resource(_) => panic!("a string"),
    }
}

fn header(request: &Request, name: &str) -> String {
    let value = request.headers().get(name, None).expect("a header");
    String::from_utf8_lossy(value.as_bytes()).into_owned()
}

#[rstest]
#[case::legacy(SignatureFormat::Legacy)]
#[case::standard(SignatureFormat::Standard)]
#[case::transitional(SignatureFormat::Transitional)]
fn test_the_request_parser_accepts_the_request(#[case] format: SignatureFormat) {
    let factory = payments().with_format(format).with_clock(clock(NOW));
    let parser = RequestParser::default()
        .with_format(format)
        .with_clock(clock(NOW));

    let mut request = factory
        .create_request(
            "/webhook/payments",
            "payments",
            "payment.succeeded",
            payload(&[("amount", 42.into())]),
            None,
        )
        .expect("a request");
    let event = parser.parse(&mut request, SECRET).expect("the event");

    assert_eq!("POST", request.get_method().unwrap().to_string_lossy());
    assert_eq!(
        "/webhook/payments",
        request.get_path_info().unwrap().to_string_lossy()
    );
    let Some(Parsed::Event(Event::Remote(event))) = event else {
        panic!("a RemoteEvent, got {event:?}");
    };
    assert_eq!("payment.succeeded", event.get_name());
    assert_eq!(header(&request, "Webhook-Id"), event.get_id());
    assert_eq!(
        Some(&Value::Int(42)),
        event.get_payload().get(&"amount".into())
    );
}

#[test]
fn test_the_event_name_is_sent_in_the_payload_unless_the_format_is_legacy() {
    let legacy = payments();
    let standard = payments().with_format(SignatureFormat::Standard);

    assert_eq!(
        PhpString::from("{\"amount\":42}"),
        content(&legacy, &[("amount", 42.into())])
    );
    assert_eq!(
        PhpString::from("{\"amount\":42,\"type\":\"payment.succeeded\"}"),
        content(&standard, &[("amount", 42.into())])
    );
    assert_eq!(
        PhpString::from("{\"type\":\"payment.succeeded\"}"),
        content(&standard, &[("type", "payment.failed".into())])
    );
}

#[rstest]
#[case::legacy(
    SignatureFormat::Legacy,
    &["content-type", "webhook-id", "webhook-timestamp", "webhook-event", "webhook-signature"]
)]
#[case::standard(
    SignatureFormat::Standard,
    &["content-type", "webhook-id", "webhook-timestamp", "webhook-signature"]
)]
fn test_the_request_carries_only_the_headers_of_a_webhook(
    #[case] format: SignatureFormat,
    #[case] headers: &[&str],
) {
    let request = payments()
        .with_format(format)
        .create_request("/", "payments", "payment.succeeded", PhpArray::new(), None)
        .expect("a request");

    let names: Vec<String> = request
        .headers()
        .keys()
        .iter()
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    assert_eq!(headers, names);
}

#[test]
fn test_the_timestamp_comes_from_the_clock() {
    let request = payments()
        .with_format(SignatureFormat::Standard)
        .with_clock(clock(NOW))
        .create_request("/", "payments", "payment.succeeded", PhpArray::new(), None)
        .expect("a request");

    assert_eq!(NOW.to_string(), header(&request, "Webhook-Timestamp"));
}

#[test]
fn test_each_request_has_its_own_id() {
    let factory = payments();
    let id = || {
        let request = factory
            .create_request("/", "payments", "payment.succeeded", PhpArray::new(), None)
            .expect("a request");
        header(&request, "Webhook-Id")
    };

    assert_ne!(id(), id());
}

#[test]
fn test_a_request_signed_with_another_secret_is_rejected() {
    let secret = format!("whsec_{}", STANDARD.encode("not the secret"));
    let mut request = payments()
        .with_format(SignatureFormat::Standard)
        .create_request(
            "/",
            "payments",
            "payment.succeeded",
            PhpArray::new(),
            Some(&secret),
        )
        .expect("a request");

    let error = RequestParser::default()
        .with_format(SignatureFormat::Standard)
        .parse(&mut request, SECRET)
        .expect_err("a RejectWebhookException");

    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error
            .as_webhook()
            .map(php2rs_rustfony_webhook::Exception::class)
    );
    assert_eq!("Signature is wrong.", error.message());
}

#[track_caller]
fn assert_cannot_sign(secrets: &[(&str, &str)], ty: &str, expected: &str) {
    let error = RequestFactory::new(secrets.iter().copied())
        .create_request("/", ty, "delivered", PhpArray::new(), None)
        .expect_err("an InvalidArgumentException");

    assert_eq!(
        Some(ExceptionClass::InvalidArgument),
        error
            .as_webhook()
            .map(php2rs_rustfony_webhook::Exception::class)
    );
    assert_eq!(expected, error.message());
}

#[test]
fn test_a_type_without_secret_is_rejected() {
    assert_cannot_sign(
        &[("payments", SECRET), ("refunds", SECRET)],
        "mailgun",
        "Cannot sign webhooks of type \"mailgun\": only the routing entries that use the generic request parser of the Webhook component can be signed (\"payments\", \"refunds\"). Create the requests of the other entries by hand.",
    );
}

#[test]
fn test_an_empty_secret_is_rejected() {
    assert_cannot_sign(
        &[("payments", "")],
        "payments",
        "A non-empty secret is required to sign webhooks of type \"payments\".",
    );
}
