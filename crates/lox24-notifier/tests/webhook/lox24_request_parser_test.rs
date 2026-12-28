//! Upstream: symfony/lox24-notifier Tests/Webhook/Lox24RequestParserTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_lox24_notifier::webhook::Lox24RequestParser;
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Create, Request};
use symfony_notifier::test::http::json_encode;
use symfony_remote_event::Event;
use symfony_remote_event::event::SmsEvent;
use symfony_webhook::client::{Parsed, RequestParserInterface};
use symfony_webhook::{ExceptionClass, Result};

#[fixture]
fn parser() -> Lox24RequestParser {
    Lox24RequestParser
}

fn arr<const N: usize>(entries: [(&str, Value); N]) -> PhpArray {
    PhpArray::from_iter(entries)
}

/// `Request::create('/test', 'POST', $parameters, [], [], $server,
/// $content)`.
fn request(parameters: PhpArray, server: PhpArray, content: &str) -> Request {
    Request::create_with(
        "/test",
        Create {
            method: Some(PhpString::from("POST")),
            parameters,
            server,
            content: content.into(),
            ..Create::default()
        },
    )
    .unwrap()
}

/// `getRequest($data, $server)`.
fn get_request(data: PhpArray, server: &[(&str, &str)]) -> Request {
    let mut all = arr([("CONTENT_TYPE", Value::from("application/json"))]);
    for (key, value) in server {
        if all.get(&(*key).into()).is_none() {
            all.insert(*key, Value::from(*value));
        }
    }
    request(PhpArray::new(), all, &json_encode(&Value::Array(data)))
}

fn parse(parser: &Lox24RequestParser, request: Request, secret: &str) -> Result<Option<Parsed>> {
    let mut request = request;
    parser.parse(&mut request, secret)
}

/// `expectException(RejectWebhookException)` and its message.
fn assert_rejected(result: Result<Option<Parsed>>, message: Option<&str>) {
    let error = result.expect_err("a RejectWebhookException");
    assert_eq!(
        Some(ExceptionClass::RejectWebhook),
        error.as_webhook().map(symfony_webhook::Exception::class),
        "{}",
        error.message()
    );
    if let Some(message) = message {
        assert!(error.message().contains(message), "{}", error.message());
    }
}

fn event(result: Result<Option<Parsed>>) -> Option<Event> {
    match result.unwrap() {
        None => None,
        Some(Parsed::Event(event)) => Some(event),
        Some(Parsed::List(_)) => panic!("one event"),
    }
}

/// `assertInstanceOf(SmsEvent)`, the id, the name and the payload.
fn assert_sms_event(event: Option<Event>, id: &str, name: &str, payload: &PhpArray) {
    let event = event.expect("an event");
    assert_eq!(SmsEvent::CLASS, event.class());
    assert_eq!(id, event.get_id());
    assert_eq!(name, event.get_name());
    assert!(Value::Array(payload.clone()).identical(&Value::Array(event.get_payload().clone())));
}

fn delivery(data: PhpArray) -> PhpArray {
    arr([
        ("id", Value::from("webhook-id")),
        ("name", Value::from("sms.delivery")),
        ("data", Value::Array(data)),
    ])
}

#[rstest]
fn testMissingBasicPayloadStructure(parser: Lox24RequestParser) {
    let request = get_request(arr([("name", Value::from("sms.delivery"))]), &[]);
    assert_rejected(
        parse(&parser, request, ""),
        Some("The required fields \"id\", \"data\" are missing from the payload."),
    );
}

#[rstest]
fn testSmsDeliveryMissingMsgId(parser: Lox24RequestParser) {
    let request = get_request(delivery(arr([("status_code", Value::Int(100))])), &[]);
    assert_rejected(
        parse(&parser, request, ""),
        Some("The required field \"id\" is missing from the delivery event payload."),
    );
}

#[rstest]
fn testSmsDeliveryMissingBothCodes(parser: Lox24RequestParser) {
    let request = get_request(delivery(arr([("id", Value::from("123"))])), &[]);
    assert_rejected(
        parse(&parser, request, ""),
        Some(
            "The required field \"status_code\" or \"dlr_code\" is missing from the delivery event payload.",
        ),
    );
}

/// Parses a delivery payload with `$data` and checks the `SmsEvent`.
fn assert_delivery_event(parser: &Lox24RequestParser, data: PhpArray, name: &str) {
    let payload = delivery(data);

    let request = get_request(payload.clone(), &[]);
    let event = event(parse(parser, request, ""));

    assert_sms_event(event, "123", name, &payload);
}

/// Parses a delivery payload with one code and checks there is no event.
fn assert_no_event(parser: &Lox24RequestParser, code: &str, value: i64) {
    let request = get_request(
        delivery(arr([("id", Value::from("123")), (code, Value::Int(value))])),
        &[],
    );

    assert!(event(parse(parser, request, "")).is_none());
}

/// Parses `$payload` and checks the rejection message.
fn assert_rejected_payload(parser: &Lox24RequestParser, payload: PhpArray, message: &str) {
    let request = get_request(payload, &[]);
    assert_rejected(parse(parser, request, ""), Some(message));
}

#[rstest]
fn testSmsDeliveryStatusCode100(parser: Lox24RequestParser) {
    assert_delivery_event(
        &parser,
        arr([("id", Value::from("123")), ("status_code", Value::Int(100))]),
        SmsEvent::DELIVERED,
    );
}

#[rstest]
fn testSmsDeliveryWithDlrCodeDelivered(parser: Lox24RequestParser) {
    assert_delivery_event(
        &parser,
        arr([
            ("id", Value::from("123")),
            ("dlr_code", Value::Int(1)),
            ("callback_data", Value::from("test-callback")),
        ]),
        SmsEvent::DELIVERED,
    );
}

#[rstest]
fn testSmsDeliveryWithDlrCodeFailed(parser: Lox24RequestParser) {
    assert_delivery_event(
        &parser,
        arr([("id", Value::from("123")), ("dlr_code", Value::Int(16))]),
        SmsEvent::FAILED,
    );
}

#[rstest]
fn testSmsDeliveryStatusCodeFailed(parser: Lox24RequestParser) {
    assert_delivery_event(
        &parser,
        arr([("id", Value::from("123")), ("status_code", Value::Int(500))]),
        SmsEvent::FAILED,
    );
}

#[rstest]
fn testSmsDeliveryDlrCodePriorityOverStatusCode(parser: Lox24RequestParser) {
    assert_delivery_event(
        &parser,
        arr([
            ("id", Value::from("123")),
            ("dlr_code", Value::Int(1)),
            ("status_code", Value::Int(500)),
        ]),
        SmsEvent::DELIVERED,
    );
}

#[rstest]
fn testSmsDeliveryStatusCode0(parser: Lox24RequestParser) {
    assert_no_event(&parser, "status_code", 0);
}

#[rstest]
fn testSmsDeliveryWithDlrCodePending(parser: Lox24RequestParser) {
    assert_no_event(&parser, "dlr_code", 2);
}

#[rstest]
fn testSmsDeliveryWithDlrCode0(parser: Lox24RequestParser) {
    assert_no_event(&parser, "dlr_code", 0);
}

#[rstest]
fn testSmsDeliveryWithDlrCode4(parser: Lox24RequestParser) {
    assert_no_event(&parser, "dlr_code", 4);
}

#[rstest]
fn testSmsDeliveryDryrun(parser: Lox24RequestParser) {
    let payload = arr([
        ("id", Value::from("webhook-id")),
        ("name", Value::from("sms.delivery.dryrun")),
        (
            "data",
            Value::Array(arr([
                ("id", Value::from("123")),
                ("status_code", Value::Int(100)),
            ])),
        ),
    ]);

    let request = get_request(payload.clone(), &[]);
    let event = event(parse(&parser, request, ""));

    assert_sms_event(event, "123", SmsEvent::DELIVERED, &payload);
}

#[rstest]
fn testMissingIdField(parser: Lox24RequestParser) {
    assert_rejected_payload(
        &parser,
        arr([
            ("name", Value::from("sms.delivery")),
            ("data", Value::Array(arr([("id", Value::from("123"))]))),
        ]),
        "The required fields \"id\" are missing from the payload.",
    );
}

#[rstest]
fn testMissingNameField(parser: Lox24RequestParser) {
    assert_rejected_payload(
        &parser,
        arr([
            ("id", Value::from("webhook-id")),
            ("data", Value::Array(arr([("id", Value::from("123"))]))),
        ]),
        "The required fields \"name\" are missing from the payload.",
    );
}

#[rstest]
fn testMissingDataField(parser: Lox24RequestParser) {
    assert_rejected_payload(
        &parser,
        arr([
            ("id", Value::from("webhook-id")),
            ("name", Value::from("sms.delivery")),
        ]),
        "The required fields \"data\" are missing from the payload.",
    );
}

#[rstest]
fn testInvalidDataFieldNotArray(parser: Lox24RequestParser) {
    assert_rejected_payload(
        &parser,
        arr([
            ("id", Value::from("webhook-id")),
            ("name", Value::from("sms.delivery")),
            ("data", Value::from("invalid-data")),
        ]),
        "The \"data\" field must be an array.",
    );
}

#[rstest]
fn testRemoteEventForUnknownEventType(parser: Lox24RequestParser) {
    let payload = arr([
        ("id", Value::from("webhook-id")),
        ("name", Value::from("custom.event")),
        ("data", Value::Array(arr([("some", Value::from("data"))]))),
    ]);

    let request = get_request(payload.clone(), &[]);
    let event = event(parse(&parser, request, "")).expect("an event");

    assert!(matches!(event, Event::Remote(_)));
    assert_eq!("webhook-id", event.get_id());
    assert_eq!("custom.event", event.get_name());
    assert!(Value::Array(payload).identical(&Value::Array(event.get_payload().clone())));
}

fn secret_payload() -> PhpArray {
    delivery(arr([
        ("id", Value::from("123")),
        ("status_code", Value::Int(100)),
    ]))
}

#[rstest]
fn testSecretIsRequiredWhenConfigured(parser: Lox24RequestParser) {
    let request = get_request(secret_payload(), &[]);
    assert_rejected(parse(&parser, request, "shared-secret"), None);
}

#[rstest]
fn testSecretMismatchIsRejected(parser: Lox24RequestParser) {
    let request = get_request(secret_payload(), &[("HTTP_X-LOX24-Token", "wrong")]);
    assert_rejected(parse(&parser, request, "shared-secret"), None);
}

#[rstest]
fn testSecretMatchIsAccepted(parser: Lox24RequestParser) {
    let request = get_request(secret_payload(), &[("HTTP_X-LOX24-Token", "shared-secret")]);
    let event = event(parse(&parser, request, "shared-secret")).expect("an event");
    assert_eq!(SmsEvent::CLASS, event.class());
}

#[rstest]
fn testJsonPayload(parser: Lox24RequestParser) {
    let payload = arr([
        ("id", Value::from("a3cd6e19-8af2-498d-ad07-c7840f1b4ac8")),
        (
            "data",
            Value::Array(arr([
                ("id", Value::from("d6c12ac4-cc7d-11ec-b6da-525400bbb7dc")),
                ("key_id", Value::Int(8207)),
                ("dlr_code", Value::Int(1)),
                ("status_code", Value::Int(100)),
                ("callback_data", Value::from("some data")),
            ])),
        ),
        ("name", Value::from("sms.delivery")),
        ("created_at", Value::Int(1_653_378_603)),
        ("api_version", Value::from("2022-05-25")),
        ("attempt_number", Value::Int(1)),
        ("attempts_total", Value::Int(4)),
        (
            "notification_task_id",
            Value::from("3378de83-de66-4de8-9d29-2b10d41bb641"),
        ),
    ]);

    let request = request(
        PhpArray::new(),
        arr([
            ("CONTENT_TYPE", Value::from("application/json")),
            ("HTTP_X-LOX24-Token", Value::from("shared-secret")),
        ]),
        &json_encode(&Value::Array(payload.clone())),
    );
    let event = event(parse(&parser, request, "shared-secret"));

    assert_sms_event(
        event,
        "d6c12ac4-cc7d-11ec-b6da-525400bbb7dc",
        SmsEvent::DELIVERED,
        &payload,
    );
}

#[rstest]
fn testFormEncodedRequestIsRejected(parser: Lox24RequestParser) {
    let request = request(
        arr([
            ("id", Value::from("webhook-id")),
            ("name", Value::from("sms.delivery")),
            (
                "data",
                Value::Array(arr([
                    ("id", Value::from("123")),
                    ("status_code", Value::Int(100)),
                ])),
            ),
        ]),
        PhpArray::new(),
        "",
    );
    assert_rejected(parse(&parser, request, ""), Some("Request does not match."));
}

#[rstest]
fn testNonObjectJsonBodyIsRejected(parser: Lox24RequestParser) {
    let request = request(
        PhpArray::new(),
        arr([("CONTENT_TYPE", Value::from("application/json"))]),
        "\"not an object\"",
    );
    assert_rejected(
        parse(&parser, request, ""),
        Some("The payload must be a JSON object."),
    );
}
