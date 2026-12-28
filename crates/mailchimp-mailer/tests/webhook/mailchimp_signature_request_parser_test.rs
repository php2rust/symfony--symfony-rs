//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Tests\Webhook\MailchimpSignatureRequestParserTest.php.
//!
//! Upstream: symfony/mailchimp-mailer Tests/Webhook/MailchimpSignatureRequestParserTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, base64};
use php2rs_rustfony_mailchimp_mailer::remote_event::MailchimpPayloadConverter;
use php2rs_rustfony_mailchimp_mailer::webhook::MailchimpRequestParser;
use symfony_http_foundation::request::Request;
use symfony_webhook::client::{Parsed, RequestParserInterface};
use symfony_webhook::hash::hash_hmac_binary;
use symfony_webhook::{ExceptionClass, Result};

use super::{events_parameters, invalid_argument, rejection, request, send_events};

const SECRET: &str = "key-0p6mqbf74lb20gzq9f4dhpn9rg3zyk26";

/// `createRequest($params)`.
fn create_request(params: PhpArray) -> Request {
    request(
        "/",
        params,
        &[("CONTENT_TYPE", "application/x-www-form-urlencoded")],
    )
}

/// `base64_encode(hash_hmac('sha1', $data, $key, true))`.
fn signature(data: &str, key: &str) -> String {
    base64::encode(&hash_hmac_binary("sha1", data.as_bytes(), key.as_bytes()).expect("a hash"))
}

/// `$request->headers->set('X-Mandrill-Signature', $signature)`.
fn sign(request: &mut Request, signature: &str) {
    request
        .headers_mut()
        .set(b"X-Mandrill-Signature", signature, true)
        .expect("set");
}

/// `parse($request)`: with the secret.
fn parse(request: &mut Request) -> Result<Option<Parsed>> {
    MailchimpRequestParser::new(MailchimpPayloadConverter).parse(request, SECRET)
}

/// `parse($request)` of a request the parser rejects: the exception.
fn rejected(request: &mut Request) -> (Option<ExceptionClass>, String) {
    rejection(&parse(request).expect_err("a RejectWebhookException"))
}

/// The `RejectWebhookException` with `message`.
fn reject(message: &str) -> (Option<ExceptionClass>, String) {
    (Some(ExceptionClass::RejectWebhook), message.to_owned())
}

/// `['mandrill_events' => $this->events()]`.
fn send_request() -> Request {
    create_request(events_parameters(Value::from(send_events())))
}

#[test]
fn testMissingSignatureIsRejected() {
    assert_eq!(reject("Signature is wrong."), rejected(&mut send_request()));
}

#[test]
fn testForgedSignatureIsRejected() {
    let mut request = send_request();
    sign(
        &mut request,
        &signature(
            &format!("http://localhost/mandrill_events{}", send_events()),
            "wrong-secret",
        ),
    );

    assert_eq!(reject("Signature is wrong."), rejected(&mut request));
}

#[test]
fn testEmptyCheckSignedWithTheRealSecretIsRejected() {
    let mut request = create_request(events_parameters(Value::from("[]")));
    sign(
        &mut request,
        &signature("http://localhost/mandrill_events[]", SECRET),
    );

    assert_eq!(reject("Signature is wrong."), rejected(&mut request));
}

#[test]
fn testEventsSignedWithAnEmptySecretAreRejected() {
    let mut request = send_request();
    sign(
        &mut request,
        &signature(
            &format!("http://localhost/mandrill_events{}", send_events()),
            "",
        ),
    );

    let error = MailchimpRequestParser::new(MailchimpPayloadConverter)
        .parse(&mut request, "")
        .expect_err("an InvalidArgumentException");

    assert_eq!("A non-empty secret is required.", invalid_argument(&error));
}

#[test]
fn testEmptyCheckIsRejectedWhenNoSecretIsConfigured() {
    let mut request = create_request(events_parameters(Value::from("[]")));
    sign(
        &mut request,
        &signature("http://localhost/mandrill_events[]", "test-webhook"),
    );

    let error = MailchimpRequestParser::new(MailchimpPayloadConverter)
        .parse(&mut request, "")
        .expect_err("an InvalidArgumentException");

    assert_eq!("A non-empty secret is required.", invalid_argument(&error));
}

#[test]
fn testNonStringEventsParameterIsRejected() {
    let mut request = create_request(events_parameters(Value::Array(PhpArray::list([
        Value::from("[]"),
    ]))));

    assert_eq!(reject("Payload malformed."), rejected(&mut request));
}

#[test]
fn testMalformedEventsWithoutSignatureAreRejectedForTheirSignature() {
    let mut request = create_request(events_parameters(Value::from(r#"{"0":0}"#)));

    assert_eq!(reject("Signature is wrong."), rejected(&mut request));
}

#[test]
fn testSignedMalformedEventsAreRejected() {
    let mut request = create_request(events_parameters(Value::from(r#"{"0":0}"#)));
    sign(
        &mut request,
        &signature(r#"http://localhost/mandrill_events{"0":0}"#, SECRET),
    );

    assert_eq!(reject("Payload malformed."), rejected(&mut request));
}

#[test]
fn testUrlIsSignedAsSentAndNotNormalized() {
    let mut request = request(
        "/hook?foo=1&bar=2",
        events_parameters(Value::from(send_events())),
        &[("CONTENT_TYPE", "application/x-www-form-urlencoded")],
    );
    sign(
        &mut request,
        &signature(
            &format!(
                "http://localhost/hook?foo=1&bar=2mandrill_events{}",
                send_events()
            ),
            SECRET,
        ),
    );

    let Some(Parsed::List(events)) = parse(&mut request).expect("parsed") else {
        panic!("a list of events");
    };
    assert_eq!(1, events.len());
}
