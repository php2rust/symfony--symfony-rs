//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Tests\Transport\AhaSendApiTransportTest.php.
//!
//! Upstream: symfony/aha-send-mailer Tests/Transport/AhaSendApiTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, Value};
use rstest::rstest;
use symfony_aha_send_mailer::event::AhaSendDeliveryEvent;
use symfony_aha_send_mailer::transport::AhaSendApiTransport;
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject, Throwable};
use symfony_mailer::header::TagHeader;
use symfony_mailer::test::api::{at, callback_client, get, json_body, json_response, strings_of};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn transport(key: &str, client: Option<SharedHttpClient>) -> AhaSendApiTransport {
    AhaSendApiTransport::new(key, client, None, None).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// `new Envelope(new Address($sender), $recipients)`.
fn envelope(sender: &str, recipients: &[&str]) -> EnvelopeRef {
    EnvelopeRef::new(
        Envelope::new(
            address(sender, ""),
            recipients.iter().map(|r| address(r, "")).collect(),
        )
        .expect("envelope"),
    )
}

/// `getPayload()` of an `ACCESS_KEY` transport, through `ReflectionMethod`.
fn payload(email: &Email, envelope: &EnvelopeRef) -> PhpArray {
    let _transport = transport("ACCESS_KEY", None);
    AhaSendApiTransport::get_payload(email, envelope).expect("payload")
}

/// `getPayload()` with alice's envelope to bob.
fn alice_payload(email: &Email) -> PhpArray {
    payload(email, &envelope("alice@system.com", &["bob@system.com"]))
}

/// `$payload['content']`.
fn content(payload: &PhpArray) -> &Value {
    at(payload, "content")
}

/// `$payload['content']['attachments'][0]`, the only attachment.
fn only_attachment(payload: &PhpArray) -> &Value {
    let Value::Array(attachments) = get(content(payload), "attachments") else {
        panic!("attachments");
    };
    assert_eq!(1, attachments.len());
    get(get(content(payload), "attachments"), 0)
}

fn has_key(value: &Value, key: &str) -> bool {
    matches!(value, Value::Array(array) if array.contains_key(&Key::from(key)))
}

/// An email with one attachment `part`.
fn with_part(part: DataPart) -> Email {
    let mut email = Email::new(None, None);
    email.add_part(part);
    email
}

#[rstest]
#[case::default(transport("KEY", None), "ahasend+api://api.ahasend.com")]
#[case::host(
    transport("KEY", None).set_host(Some("example.com")),
    "ahasend+api://example.com"
)]
#[case::host_port(
    transport("KEY", None).set_host(Some("example.com")).set_port(Some(99)),
    "ahasend+api://example.com:99"
)]
fn testToString(#[case] transport: AhaSendApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let mut email = Email::new(None, None);
    email
        .from([address("foo@example.com", "Ms. Foo Bar")])
        .expect("from");
    email
        .to([address("bar@example.com", "Mr. Recipient")])
        .expect("to");
    email.bcc(["baz@example.com"]).expect("bcc");
    email.subject("An email").expect("subject");
    email
        .text(Some(Body::from("Test email body")), "utf-8")
        .expect("text");
    email
        .html(
            Some(Body::from(
                "<html lang=\"en\"><body><p>Test email body</p></body></html>",
            )),
            "utf-8",
        )
        .expect("html");
    email
        .reply_to([address("bar2@example.com", "Mr. Recipient")])
        .expect("reply to");

    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.ahasend.com/v1/email/send", url);
        let headers = strings_of(at(options, "headers"));
        let headers = if headers.is_empty() {
            strings_of(at(options, "request_headers"))
        } else {
            headers
        };
        assert!(headers[0].contains("X-Api-Key: foo"));

        let body = Value::Array(json_body(options));
        let text = |value: &Value| value.clone();
        assert_eq!(
            Value::from("foo@example.com"),
            text(get(get(&body, "from"), "email"))
        );
        assert_eq!(
            Value::from("Ms. Foo Bar"),
            text(get(get(&body, "from"), "name"))
        );
        let recipients = get(&body, "recipients");
        assert_eq!(
            Value::from("bar@example.com"),
            text(get(get(recipients, 0), "email"))
        );
        assert_eq!(
            Value::from("Mr. Recipient"),
            text(get(get(recipients, 0), "name"))
        );
        assert_eq!(
            Value::from("baz@example.com"),
            text(get(get(recipients, 1), "email"))
        );
        assert!(!has_key(get(recipients, 1), "name"));
        let content = get(&body, "content");
        assert_eq!(Value::from("An email"), text(get(content, "subject")));
        assert_eq!(
            Value::from("Test email body"),
            text(get(content, "text_body"))
        );
        assert_eq!(
            Value::from("<html lang=\"en\"><body><p>Test email body</p></body></html>"),
            text(get(content, "html_body"))
        );
        assert_eq!(
            Value::from("bar2@example.com"),
            text(get(get(content, "reply_to"), "email"))
        );
        assert_eq!(
            Value::from("Mr. Recipient"),
            text(get(get(content, "reply_to"), "name"))
        );
        assert!(!has_key(get(content, "headers"), "Bcc"));

        let mut result = PhpArray::new();
        result.insert("success_count", Value::from(3));
        result.insert("fail_count", Value::from(0));
        result.insert("failed_recipients", Value::Array(PhpArray::new()));
        result.insert("errors", Value::Array(PhpArray::new()));
        json_response(&Value::Array(result), 201)
    });

    transport("foo", Some(client))
        .send(&SharedMessage::new(email), None)
        .expect("sent");
}

/// The dispatcher stub: it keeps the `AhaSendDeliveryEvent`s.
#[derive(Default)]
struct Dispatcher {
    events: Mutex<Vec<AhaSendDeliveryEvent>>,
}

impl EventDispatcherInterface for Dispatcher {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> Result<(), Throwable> {
        if let Some(event) = event.downcast_ref::<AhaSendDeliveryEvent>() {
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
    let client = callback_client(|_, _, _| {
        let mut result = PhpArray::new();
        result.insert("success_count", Value::from(0));
        result.insert("fail_count", Value::from(1));
        result.insert(
            "failed_recipients",
            Value::Array(PhpArray::list([Value::from("someone@gmil.com")])),
        );
        result.insert(
            "errors",
            Value::Array(PhpArray::list([Value::from(
                "someone@gmil.com: Invalid recipient",
            )])),
        );
        json_response(&Value::Array(result), 201)
    });

    let mut email = Email::new(None, None);
    email
        .from([address("foo@example.com", "Ms. Foo Bar")])
        .expect("from");
    email
        .to([address("someone@gmil.com", "Mr. Someone")])
        .expect("to");
    email.subject("An email").expect("subject");
    email
        .text(Some(Body::from("Test email body")), "utf-8")
        .expect("text");

    let expected_event = AhaSendDeliveryEvent::new("someone@gmil.com: Invalid recipient");

    let dispatcher = Arc::new(Dispatcher::default());
    let transport = AhaSendApiTransport::new(
        "foo",
        Some(client),
        Some(dispatcher.clone() as Arc<dyn EventDispatcherInterface>),
        None,
    )
    .expect("transport");

    transport
        .send(&SharedMessage::new(email), None)
        .expect("sent");

    let events = dispatcher
        .events
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    for event in events.iter() {
        assert_eq!(&expected_event, event);
    }
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    let payload = alice_payload(&email);

    assert!(has_key(content(&payload), "headers"));
    assert!(has_key(get(content(&payload), "headers"), "foo"));
    assert_eq!(
        &Value::from("bar"),
        get(get(content(&payload), "headers"), "foo")
    );
}

#[test]
fn testBccHeaderIsNotSentWhateverTheCaseOfItsName() {
    let mut email = Email::new(None, None);
    email.from(["foo@example.com"]).expect("from");
    email.to(["bar@example.com"]).expect("to");
    email
        .text(Some(Body::from("content")), "utf-8")
        .expect("text");
    email
        .get_headers_mut()
        .add_mailbox_list_header("BCC", ["baz@example.com"])
        .expect("header");
    let envelope =
        EnvelopeRef::new(Envelope::create(&SharedMessage::new(email.clone())).expect("envelope"));

    let payload = payload(&email, &envelope);

    let emails: Vec<String> = match at(&payload, "recipients") {
        Value::Array(recipients) => recipients
            .values()
            .map(|recipient| symfony_mailer::test::api::string_of(get(recipient, "email")))
            .collect(),
        _ => Vec::new(),
    };
    assert_eq!(vec!["bar@example.com", "baz@example.com"], emails);
    assert!(!has_key(content(&payload), "headers"));
}

#[test]
fn testReplyTo() {
    let from = "from@example.com";
    let to = "to@example.com";
    let reply_to = "replyto@example.com";
    let mut email = Email::new(None, None);
    email.from([from]).expect("from");
    email.to([to]).expect("to");
    email.reply_to([reply_to]).expect("reply to");
    email
        .text(Some(Body::from("content")), "utf-8")
        .expect("text");

    let payload = payload(&email, &envelope(from, &[to]));

    assert!(payload.contains_key(&Key::from("from")));
    assert!(has_key(at(&payload, "from"), "email"));
    assert_eq!(&Value::from(from), get(at(&payload, "from"), "email"));

    assert!(has_key(content(&payload), "reply_to"));
    assert!(has_key(get(content(&payload), "reply_to"), "email"));
    assert_eq!(
        &Value::from(reply_to),
        get(get(content(&payload), "reply_to"), "email")
    );
}

#[test]
fn testEnvelopeSenderAndRecipients() {
    let from = "from@example.com";
    let to = "to@example.com";
    let envelope_from = "envelopefrom@example.com";
    let envelope_to = "envelopeto@example.com";
    let mut email = Email::new(None, None);
    email.from([from]).expect("from");
    email.to([to]).expect("to");
    email.cc(["cc@example.com"]).expect("cc");
    email.bcc(["bcc@example.com"]).expect("bcc");
    email
        .text(Some(Body::from("content")), "utf-8")
        .expect("text");

    let payload = payload(
        &email,
        &envelope(
            envelope_from,
            &[envelope_to, "cc@example.com", "bcc@example.com"],
        ),
    );

    assert!(payload.contains_key(&Key::from("from")));
    assert!(has_key(at(&payload, "from"), "email"));
    assert_eq!(
        &Value::from(envelope_from),
        get(at(&payload, "from"), "email")
    );

    assert!(payload.contains_key(&Key::from("recipients")));
    assert!(has_key(get(at(&payload, "recipients"), 0), "email"));
    let Value::Array(recipients) = at(&payload, "recipients") else {
        panic!("recipients");
    };
    assert_eq!(3, recipients.len());
    assert_eq!(
        &Value::from(envelope_to),
        get(get(at(&payload, "recipients"), 0), "email")
    );
}

#[test]
fn testTagHeaders() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(TagHeader::create("category-one").expect("tag"))
        .expect("add");
    email
        .get_headers_mut()
        .add(TagHeader::create("category-two").expect("tag"))
        .expect("add");

    let payload = alice_payload(&email);
    let headers = get(content(&payload), "headers");

    assert!(has_key(content(&payload), "headers"));
    assert!(has_key(headers, "AhaSend-Tags"));

    let Value::Array(all) = headers else {
        panic!("headers");
    };
    assert_eq!(1, all.len());
    let tags = symfony_mailer::test::api::string_of(get(headers, "AhaSend-Tags"));
    assert_eq!(2, tags.split(',').count());

    assert_eq!("category-one,category-two", tags);
}

#[test]
fn testInlineWithCustomContentId() {
    let mut image_part =
        DataPart::new("text-contents", Some(b"text.txt"), None, None).expect("part");
    image_part.as_inline();
    image_part
        .set_content_id("content-identifier@symfony")
        .expect("cid");

    let payload = alice_payload(&with_part(image_part));
    let attachment = only_attachment(&payload);

    assert!(has_key(attachment, "content_id"));
    assert_eq!(
        &Value::from("content-identifier@symfony"),
        get(attachment, "content_id")
    );
}

#[test]
fn testInlineWithoutCustomContentId() {
    let mut image_part =
        DataPart::new("text-contents", Some(b"text.txt"), None, None).expect("part");
    image_part.as_inline();

    let payload = alice_payload(&with_part(image_part));
    let attachment = only_attachment(&payload);

    assert!(has_key(attachment, "content_id"));
    assert_eq!(&Value::from("text.txt"), get(attachment, "content_id"));
}

#[test]
fn testAttachmentWithBase64Encoding() {
    let text_part = DataPart::new("image-contents", Some(b"image.png"), None, None).expect("part");

    let payload = alice_payload(&with_part(text_part));
    let attachment = only_attachment(&payload);

    assert!(has_key(attachment, "base64"));
    assert_eq!(&Value::Bool(true), get(attachment, "base64"));
    assert_ne!(&Value::from("image-contents"), get(attachment, "data"));
}

#[test]
fn testAttachmentWithoutBase64Encoding() {
    let text_part =
        DataPart::new("text-contents", Some(b"text.txt"), Some("text/plain"), None).expect("part");

    let payload = alice_payload(&with_part(text_part));
    let attachment = only_attachment(&payload);

    assert!(has_key(attachment, "base64"));
    assert_eq!(&Value::Bool(false), get(attachment, "base64"));
}
