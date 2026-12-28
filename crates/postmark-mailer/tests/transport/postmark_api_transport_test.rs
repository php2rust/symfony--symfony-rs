//! Port of Symfony\Component\Mailer\Bridge\Postmark\Tests\Transport\PostmarkApiTransportTest.php.
//!
//! Upstream: symfony/postmark-mailer Tests/Transport/PostmarkApiTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_postmark_mailer::event::PostmarkDeliveryEvent;
use php2rs_rustfony_postmark_mailer::transport::{MessageStreamHeader, PostmarkApiTransport};
use rstest::rstest;
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject, Throwable};
use symfony_mailer::exception::Class;
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::{
    array, at, callback_client, header_line, json_body, json_response, template_email,
    tracked_email,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

const HTTP_TRANSPORT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\HttpTransportException";

fn transport(client: Option<SharedHttpClient>) -> PostmarkApiTransport {
    PostmarkApiTransport::new("KEY", client, None, None).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// `new Envelope(new Address('alice@system.com'), [new
/// Address('bob@system.com')])`.
fn envelope() -> EnvelopeRef {
    EnvelopeRef::new(
        Envelope::new(
            address("alice@system.com", ""),
            vec![address("bob@system.com", "")],
        )
        .expect("envelope"),
    )
}

/// `getPayload()` of an `ACCESS_KEY` transport, through `ReflectionMethod`.
fn payload(email: &Email) -> symfony_mailer::exception::Result<PhpArray> {
    PostmarkApiTransport::new("ACCESS_KEY", None, None, None)
        .expect("transport")
        .get_payload(email, &envelope())
}

/// The mail of the send tests.
fn hello_mail() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    mail
}

/// The `HttpTransportException` message of a send to port 8984.
fn send_error(client: SharedHttpClient) -> String {
    let error = transport(Some(client))
        .set_port(Some(8984))
        .send(&SharedMessage::new(hello_mail()), None)
        .expect_err("an HttpTransportException");
    assert!(error.is_a(HTTP_TRANSPORT_EXCEPTION));
    error.message().to_string()
}

/// A JSON response of `pairs` with the status `http_code`.
fn json(pairs: &[(&str, Value)], http_code: i64) -> SharedHttpClient {
    let mut body = PhpArray::new();
    for (key, value) in pairs {
        body.insert(*key, value.clone());
    }
    let body = Value::Array(body);
    callback_client(move |_, _, _| json_response(&body, http_code))
}

#[rstest]
#[case::default(transport(None), "postmark+api://api.postmarkapp.com")]
#[case::host(transport(None).set_host(Some("example.com")), "postmark+api://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "postmark+api://example.com:99"
)]
fn testToString(#[case] transport: PostmarkApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    let payload = payload(&email).expect("payload");

    let mut header = PhpArray::new();
    header.insert("Name", Value::from("foo"));
    header.insert("Value", Value::from("bar"));
    assert_eq!(
        &Value::Array(PhpArray::list([Value::Array(header)])),
        at(&payload, "Headers")
    );
}

#[test]
fn testBypassHeaders() {
    let mut email = Email::new(None, None);
    email
        .date(DateTimeImmutable::new("now", None).expect("date"))
        .expect("date");

    let payload = payload(&email).expect("payload");

    assert!(!payload.contains_key(&Key::from("Headers")));
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.postmarkapp.com/email", url);
        assert!(
            header_line(options, 1)
                .to_lowercase()
                .contains(&"X-Postmark-Server-Token: KEY".to_lowercase())
        );

        let body = json_body(options);
        assert_eq!(
            &Value::from("\"Fabien\" <fabpot@symfony.com>"),
            at(&body, "From")
        );
        assert_eq!(
            &Value::from("\"Saif Eddin\" <saif.gmati@symfony.com>"),
            at(&body, "To")
        );
        assert_eq!(&Value::from("Hello!"), at(&body, "Subject"));
        assert_eq!(&Value::from("Hello There!"), at(&body, "TextBody"));

        let mut response = PhpArray::new();
        response.insert("MessageID", Value::from("foobar"));
        json_response(&Value::Array(response), 200)
    });

    let message = transport(Some(client))
        .send(&SharedMessage::new(hello_mail()), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testSendThrowsForErrorResponse() {
    let client = json(
        &[
            ("Message", Value::from("i'm a teapot")),
            ("ErrorCode", Value::from(418)),
        ],
        418,
    );

    assert!(send_error(client).contains("Unable to send an email: i'm a teapot (code 418)."));
}

#[test]
fn testSendThrowsForRequestSizeLimitExceededResponse() {
    // Postmark returns this alternate payload shape (lowercase "message",
    // no "ErrorCode") when the request exceeds the service-wide size limit.
    let client = json(
        &[
            ("message", Value::from("Request size limit exceeded")),
            ("request_id", Value::from("abc-123")),
        ],
        413,
    );

    assert!(
        send_error(client)
            .contains("Unable to send an email: Request size limit exceeded (code 0).")
    );
}

#[test]
fn testSendThrowsWithStatusCodeFallbackWhenResponseHasNoMessage() {
    let client = json(&[("request_id", Value::from("abc-123"))], 502);

    assert!(send_error(client).contains("Unable to send an email: HTTP 502 (code 0)."));
}

/// A dispatcher stub that keeps the `PostmarkDeliveryEvent`s.
#[derive(Default)]
struct Dispatcher {
    events: Mutex<Vec<PostmarkDeliveryEvent>>,
}

impl EventDispatcherInterface for Dispatcher {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> Result<(), Throwable> {
        if let Some(event) = event.downcast_ref::<PostmarkDeliveryEvent>() {
            self.events
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(event.clone());
        }
        Ok(())
    }
}

#[test]
fn testSendDeliveryEventIsDispatched() {
    let client = json(
        &[
            ("Message", Value::from("Inactive recipient")),
            ("ErrorCode", Value::from(406)),
        ],
        422,
    );

    let mail = hello_mail();
    let expected_event =
        PostmarkDeliveryEvent::new("Inactive recipient", 406, mail.get_headers().clone());

    let dispatcher = Arc::new(Dispatcher::default());
    let transport = PostmarkApiTransport::new(
        "KEY",
        Some(client),
        Some(dispatcher.clone() as Arc<dyn EventDispatcherInterface>),
        None,
    )
    .expect("transport")
    .set_port(Some(8984));

    transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent");

    let events = dispatcher
        .events
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    // upstream's stub checks each PostmarkDeliveryEvent it gets; one is sent
    let [event] = events.as_slice() else {
        panic!("one PostmarkDeliveryEvent, got {}", events.len());
    };
    assert_eq!(expected_event.get_message(), event.get_message());
    assert_eq!(expected_event.get_error_code(), event.get_error_code());
    assert_eq!(
        expected_event.get_headers().to_array().expect("headers"),
        event.get_headers().to_array().expect("headers")
    );
}

#[test]
fn testTagAndMetadataAndMessageStreamHeaders() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(TagHeader::create("password-reset").expect("tag"))
        .expect("header")
        .add(MetadataHeader::create("Color", "blue").expect("metadata"))
        .expect("header")
        .add(MetadataHeader::create("Client-ID", "12345").expect("metadata"))
        .expect("header")
        .add(MessageStreamHeader::create("broadcasts").expect("stream"))
        .expect("header");

    let payload = payload(&email).expect("payload");

    assert!(!payload.contains_key(&Key::from("Headers")));
    assert_eq!(&Value::from("password-reset"), at(&payload, "Tag"));
    let mut metadata = PhpArray::new();
    metadata.insert("Color", Value::from("blue"));
    metadata.insert("Client-ID", Value::from("12345"));
    assert_eq!(&Value::Array(metadata), at(&payload, "Metadata"));
    assert_eq!(&Value::from("broadcasts"), at(&payload, "MessageStream"));
}

#[test]
fn testMultipleTagsAreNotAllowed() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(TagHeader::create("tag1").expect("tag"))
        .expect("header")
        .add(TagHeader::create("tag2").expect("tag"))
        .expect("header");

    let error = payload(&email).expect_err("a TransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
}

#[test]
fn testSendRemoteTemplate() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.postmarkapp.com/email/withTemplate", url);

        let body = json_body(options);
        assert_eq!(&Value::Int(12345), at(&body, "TemplateId"));
        assert_eq!(&array(r#"{"name": "Fabien"}"#), at(&body, "TemplateModel"));
        for key in ["TemplateAlias", "Subject", "TextBody", "HtmlBody"] {
            assert!(!body.contains_key(&Key::from(key)));
        }

        json_response(&array(r#"{"MessageID": "foobar"}"#), 200)
    });

    let mut mail = template_email("12345", r#"{"name": "Fabien"}"#);
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");

    let message = transport(Some(client))
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testRemoteTemplateWithAlias() {
    let payload = payload(&template_email("welcome", "[]")).expect("payload");

    assert_eq!(&Value::from("welcome"), at(&payload, "TemplateAlias"));
    assert!(!payload.contains_key(&Key::from("TemplateId")));
    let model = at(&payload, "TemplateModel");
    assert_eq!("stdClass", model.debug_type());
    assert_eq!(
        b"{}",
        php2rs_compatibility_tools::value::json::encode(model, 0, 512)
            .expect("JSON")
            .json
            .expect("JSON")
            .as_bytes()
    );
}

#[test]
fn testRemoteTemplateRejectsSubject() {
    let mut email = template_email("welcome", "[]");
    email.subject("Hello!").expect("subject");

    let error = payload(&email).expect_err("an InvalidArgumentException");

    assert_eq!(&Class::InvalidArgument, error.class());
    assert_eq!(
        "Postmark does not support overriding the subject of a template; define the subject in the template itself.",
        error.message()
    );
}

#[test]
fn testTrackingHeader() {
    for (flag, links) in [(true, "HtmlAndText"), (false, "None")] {
        let payload = payload(&tracked_email(Some(flag), Some(flag))).expect("payload");

        assert_eq!(&Value::Bool(flag), at(&payload, "TrackOpens"));
        assert_eq!(&Value::from(links), at(&payload, "TrackLinks"));
    }
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    let payload = payload(&tracked_email(Some(false), None)).expect("payload");

    assert_eq!(&Value::Bool(false), at(&payload, "TrackOpens"));
    assert!(!payload.contains_key(&Key::from("TrackLinks")));
}
