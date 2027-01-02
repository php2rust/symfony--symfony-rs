//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Tests\Transport\AhaSendApiTransportTest.php.
//!
//! Upstream: symfony/aha-send-mailer Tests/Transport/AhaSendApiTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64};
use php2rs_rustfony_aha_send_mailer::event::AhaSendDeliveryEvent;
use php2rs_rustfony_aha_send_mailer::transport::AhaSendApiTransport;
use rstest::rstest;
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject, Throwable};
use symfony_mailer::exception::Class;
use symfony_mailer::header::{TagHeader, TrackingHeader};
use symfony_mailer::test::api::{
    array, assert_json, at, callback_client, exchange, get, has_key, json_body, json_response,
    mail, path, string_of, strings_of, zero_bodies, zero_names,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn transport(key: &str, client: Option<SharedHttpClient>) -> AhaSendApiTransport {
    AhaSendApiTransport::new(key, client, None, None, None).expect("transport")
}

/// `new AhaSendApiTransport('aha-sk-'.$key, $client, accountId: $accountId)`.
fn v2(key: &str, account_id: &str, client: Option<SharedHttpClient>) -> AhaSendApiTransport {
    AhaSendApiTransport::new(
        format!("aha-sk-{key}"),
        client,
        None,
        None,
        Some(account_id),
    )
    .expect("transport")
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

/// `getLegacyPayload()` of an `ACCESS_KEY` transport, through `ReflectionMethod`.
fn payload(email: &Email, envelope: &EnvelopeRef) -> PhpArray {
    let _transport = transport("ACCESS_KEY", None);
    AhaSendApiTransport::get_legacy_payload(email, envelope).expect("payload")
}

/// `getLegacyPayload()` with alice's envelope to bob.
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

/// An email with one attachment `part`.
fn with_part(part: DataPart) -> Email {
    let mut email = Email::new(None, None);
    email.add_part(part);
    email
}

#[rstest]
#[case::default(transport("KEY", None), "ahasend+api://api.ahasend.com")]
#[case::v2(v2("KEY", "ACCOUNT-ID", None), "ahasend+api://api.ahasend.com")]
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
fn testV2ApiKeyWithoutAccountId() {
    let error = AhaSendApiTransport::new("aha-sk-KEY", None, None, None, None)
        .expect_err("an IncompleteDsnException");

    assert_eq!(&Class::IncompleteDsn, error.class());
    assert_eq!(
        "A v2 AhaSend API key requires an account id: use the \"ahasend+api://API_KEY:ACCOUNT_ID@default\" DSN.",
        error.message()
    );
}

/// The message of the deprecated v1 API.
const V1_DEPRECATION: &str = "Since symfony/aha-send-mailer 8.2: Sending through the legacy AhaSend v1 API is deprecated, use a v2 API key and add your account id to the DSN.";

/// `$transport->send($email)`, with the messages of the deprecations.
fn send_v1(transport: &AhaSendApiTransport, email: Email) -> Vec<String> {
    let (sent, deprecations) =
        symfony_deprecation_contracts::collect(|| transport.send(&SharedMessage::new(email), None));
    sent.expect("sent");
    deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect()
}

/// The email of `testSendV1()` and `testSendV2()`.
fn full_email() -> Email {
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
    email
}

#[test]
fn testSendV1() {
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

    assert_eq!(
        vec![V1_DEPRECATION],
        send_v1(&transport("foo", Some(client)), full_email())
    );
}

#[test]
fn testSendV2() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://api.ahasend.com/v2/accounts/SAMPLE-ACCOUNT-ID/messages",
            url
        );
        assert!(strings_of(at(options, "headers"))[0].contains("Authorization: Bearer aha-sk-foo"));

        let body = Value::Array(json_body(options));
        for (key, expected) in [
            ("from.email", "foo@example.com"),
            ("from.name", "Ms. Foo Bar"),
            ("recipients.0.email", "bar@example.com"),
            ("recipients.0.name", "Mr. Recipient"),
            ("recipients.1.email", "baz@example.com"),
            ("subject", "An email"),
            ("text_content", "Test email body"),
            (
                "html_content",
                "<html lang=\"en\"><body><p>Test email body</p></body></html>",
            ),
            ("reply_to.email", "bar2@example.com"),
            ("reply_to.name", "Mr. Recipient"),
        ] {
            assert_eq!(&Value::from(expected), path(&body, key), "{key}");
        }
        assert!(!has_key(path(&body, "recipients.1"), "name"));
        assert!(!has_key(get(&body, "headers"), "Bcc"));

        json_response(
            &array(
                r#"{"object": "list", "data": [
                    {"object": "message", "id": "3f8e2b1a-7c4d-4e2a-9b1e-2f3a4b5c6d7e", "recipient": {"email": "bar@example.com", "name": "Mr. Recipient"}, "status": "queued", "error": null},
                    {"object": "message", "id": "8a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d", "recipient": {"email": "baz@example.com"}, "status": "queued", "error": null}
                ]}"#,
            ),
            202,
        )
    });

    let sent_message = v2("foo", "SAMPLE-ACCOUNT-ID", Some(client))
        .send(&SharedMessage::new(full_email()), None)
        .expect("sent")
        .expect("a sent message");

    assert_eq!(
        "3f8e2b1a-7c4d-4e2a-9b1e-2f3a4b5c6d7e",
        sent_message.get_message_id()
    );
}

/// `provideSendResponses()`.
#[rstest]
#[case::message_id_in_message_id_header(
    r#"[{"object": "message", "id": "0199f1c2-7c4d-4e2a-9b1e-2f3a4b5c6d7e", "message_id_header": "<0199f1c2-7c4d-4e2a-9b1e-2f3a4b5c6d7e@example.com>", "recipient": {"email": "bar@example.com"}, "status": "queued", "error": null}]"#
)]
#[case::message_id_in_id_before_message_id_header_was_added(
    r#"[{"object": "message", "id": "<0199f1c2-7c4d-4e2a-9b1e-2f3a4b5c6d7e@example.com>", "recipient": {"email": "bar@example.com"}, "status": "queued", "error": null}]"#
)]
#[case::the_first_recipient_was_rejected(
    r#"[{"object": "message", "id": null, "message_id_header": null, "recipient": {"email": "someone@gmil.com"}, "status": "error", "error": "someone@gmil.com: Invalid recipient"},
        {"object": "message", "id": "0199f1c2-7c4d-4e2a-9b1e-2f3a4b5c6d7e", "message_id_header": "<0199f1c2-7c4d-4e2a-9b1e-2f3a4b5c6d7e@example.com>", "recipient": {"email": "bar@example.com"}, "status": "queued", "error": null}]"#
)]
fn testTheMessageIdIsTheMessageIdHeaderWithoutAngleBracketsV2(#[case] data: &'static str) {
    let client = callback_client(move |_, _, _| {
        json_response(
            &array(&format!(r#"{{"object": "list", "data": {data}}}"#)),
            202,
        )
    });

    let sent_message = v2("foo", "SAMPLE-ACCOUNT-ID", Some(client))
        .send(&SharedMessage::new(full_email()), None)
        .expect("sent")
        .expect("a sent message");

    assert_eq!(
        "0199f1c2-7c4d-4e2a-9b1e-2f3a4b5c6d7e@example.com",
        sent_message.get_message_id()
    );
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
fn testSendDeliveryEventIsDispatchedV1() {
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
        None,
    )
    .expect("transport");

    assert_eq!(vec![V1_DEPRECATION], send_v1(&transport, email));

    let events = dispatcher
        .events
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    for event in events.iter() {
        assert_eq!(&expected_event, event);
    }
}

#[test]
fn testSendDeliveryEventIsDispatchedV2PerFailedRecipient() {
    let client = callback_client(|_, _, _| {
        json_response(
            &array(
                r#"{"object": "list", "data": [
                    {"object": "message", "id": null, "recipient": {"email": "someone@gmil.com", "name": "Mr. Someone"}, "status": "error", "error": "someone@gmil.com: Invalid recipient"},
                    {"object": "message", "id": "3f8e2b1a-7c4d-4e2a-9b1e-2f3a4b5c6d7e", "recipient": {"email": "someoneelse@example.com"}, "status": "queued", "error": null},
                    {"object": "message", "id": null, "recipient": {"email": "other@gmil.com"}, "status": "error", "error": "other@gmil.com: Invalid recipient"}
                ]}"#,
            ),
            202,
        )
    });

    let mut email = Email::new(None, None);
    email
        .from([address("foo@example.com", "Ms. Foo Bar")])
        .expect("from");
    email
        .to([
            address("someone@gmil.com", "Mr. Someone"),
            address("someoneelse@example.com", ""),
            address("other@gmil.com", ""),
        ])
        .expect("to");
    email.subject("An email").expect("subject");
    email
        .text(Some(Body::from("Test email body")), "utf-8")
        .expect("text");

    let dispatcher = Arc::new(Dispatcher::default());
    let sent_message = AhaSendApiTransport::new(
        "aha-sk-foo",
        Some(client),
        Some(dispatcher.clone() as Arc<dyn EventDispatcherInterface>),
        None,
        Some("SAMPLE-ACCOUNT-ID"),
    )
    .expect("transport")
    .send(&SharedMessage::new(email), None)
    .expect("sent")
    .expect("a sent message");

    let events = dispatcher
        .events
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    assert_eq!(
        [
            AhaSendDeliveryEvent::new("someone@gmil.com: Invalid recipient"),
            AhaSendDeliveryEvent::new("other@gmil.com: Invalid recipient"),
        ],
        events.as_slice()
    );
    drop(events);
    assert_eq!(
        "3f8e2b1a-7c4d-4e2a-9b1e-2f3a4b5c6d7e",
        sent_message.get_message_id()
    );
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
            .map(|recipient| string_of(get(recipient, "email")))
            .collect(),
        _ => Vec::new(),
    };
    assert_eq!(vec!["bar@example.com", "baz@example.com"], emails);
    assert!(!has_key(content(&payload), "headers"));
}

#[test]
fn testBccHeaderIsNotSentWhateverTheCaseOfItsNameV2() {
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

    let payload =
        Value::Array(AhaSendApiTransport::get_payload(&email, &envelope).expect("payload"));

    assert_eq!(
        &array(r#"[{"email": "bar@example.com"}, {"email": "baz@example.com"}]"#),
        get(&payload, "recipients")
    );
    assert!(!has_key(&payload, "headers"));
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
    let tags = string_of(get(headers, "AhaSend-Tags"));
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
    assert_eq!("text-contents", string_of(get(attachment, "data")));
}

/// `getPayload()` with alice's envelope to bob.
fn payload_v2(email: &Email) -> Value {
    let envelope = envelope("alice@system.com", &["bob@system.com"]);
    Value::Array(AhaSendApiTransport::get_payload(email, &envelope).expect("payload"))
}

/// An email with the header `new TrackingHeader($opens, $clicks)`.
fn tracked(opens: Option<bool>, clicks: Option<bool>) -> Email {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(TrackingHeader::create(opens, clicks).expect("tracking"))
        .expect("add");
    email
}

#[test]
fn testTagHeadersV2() {
    let mut email = Email::new(None, None);
    for tag in ["category-one", "category-two"] {
        email
            .get_headers_mut()
            .add(TagHeader::create(tag).expect("tag"))
            .expect("add");
    }

    let payload = payload_v2(&email);

    assert_eq!(
        &array(r#"["category-one", "category-two"]"#),
        get(&payload, "tags")
    );
    assert!(!has_key(&payload, "headers"));
    assert!(!email.get_headers().has("AhaSend-Tags"));
}

#[test]
fn testCustomHeaderV2() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    let payload = payload_v2(&email);

    assert_eq!(&array(r#"{"foo": "bar"}"#), get(&payload, "headers"));
    assert!(!has_key(&payload, "tags"));
}

#[test]
fn testAttachmentsV2() {
    let mut inline_part =
        DataPart::new("text-contents", Some(b"text.txt"), None, None).expect("part");
    inline_part.as_inline();
    inline_part
        .set_content_id("content-identifier@symfony")
        .expect("cid");
    let mut email = with_part(inline_part);
    email.add_part(DataPart::new("image-contents", Some(b"image.png"), None, None).expect("part"));

    let payload = payload_v2(&email);

    let Value::Array(attachments) = get(&payload, "attachments") else {
        panic!("attachments");
    };
    assert_eq!(2, attachments.len());
    assert_eq!(
        &Value::from("content-identifier@symfony"),
        path(&payload, "attachments.0.content_id")
    );
    assert_eq!(&Value::Bool(true), path(&payload, "attachments.1.base64"));
    assert_eq!(
        &Value::from(php2rs_compatibility_tools::value::base64::encode(
            b"image-contents"
        )),
        path(&payload, "attachments.1.data")
    );
}

#[test]
fn testTrackingHeaderV2() {
    let payload = payload_v2(&tracked(Some(true), Some(false)));

    assert_eq!(&Value::Bool(true), path(&payload, "tracking.open"));
    assert_eq!(&Value::Bool(false), path(&payload, "tracking.click"));
    assert!(!has_key(&payload, "headers"));
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependentlyV2() {
    let payload = payload_v2(&tracked(Some(false), None));

    assert_eq!(&Value::Bool(false), path(&payload, "tracking.open"));
    assert!(!has_key(get(&payload, "tracking"), "click"));
}

#[test]
fn testTrackingHeaderV1() {
    let payload = alice_payload(&tracked(Some(true), Some(false)));

    assert!(!payload.contains_key(&Key::from("tracking")));
    assert_eq!(
        &array(r#"{"AhaSend-Track-Opens": "true", "AhaSend-Track-Clicks": "false"}"#),
        get(content(&payload), "headers")
    );
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependentlyV1() {
    let payload = alice_payload(&tracked(None, Some(false)));

    assert_eq!(
        &array(r#"{"AhaSend-Track-Clicks": "false"}"#),
        get(content(&payload), "headers")
    );
}

#[test]
fn testExplicitAhaSendTrackingHeaderWinsOverTrackingHeaderV1() {
    let mut email = tracked(Some(true), None);
    email
        .get_headers_mut()
        .add_text_header("AhaSend-Track-Opens", "false")
        .expect("header");

    let payload = alice_payload(&email);

    assert_eq!(
        &Value::from("false"),
        get(get(content(&payload), "headers"), "AhaSend-Track-Opens")
    );
}

#[test]
fn testNonUtf8TextAttachmentIsSentWithBase64Encoding() {
    let contents = b"caf\xE9".to_vec();
    let mut email = mail("foo@example.com", &["bar@example.com"]);
    email
        .text(Some(Body::from("content")), "utf-8")
        .expect("text")
        .attach(contents.clone(), Some(b"latin1.txt"), Some("text/plain"))
        .expect("an attachment");

    let exchange = exchange(
        |client| v2("aha-sk-foo", "ACCOUNT_ID", Some(client)),
        email,
        None,
        (r#"{"data":[{"id":"message-id"}]}"#, 202),
    );

    assert!(exchange.sent.is_ok());
    let attachment = path(&exchange.body, "attachments.0");
    assert_eq!("text/plain", string_of(get(attachment, "content_type")));
    assert_eq!(&Value::Bool(true), get(attachment, "base64"));
    assert_eq!(
        base64::encode(&contents),
        string_of(get(attachment, "data"))
    );
}

#[test]
fn testBodiesEqualToZero() {
    let body = exchange(
        |client| v2("aha-sk-foo", "ACCOUNT_ID", Some(client)),
        zero_bodies(),
        None,
        ("{}", 200),
    )
    .body;

    assert_eq!("0", string_of(path(&body, "text_content")));
    assert_eq!("0", string_of(path(&body, "html_content")));

    let body = exchange(
        |client| transport("ACCESS_KEY", Some(client)),
        zero_bodies(),
        None,
        ("{}", 201),
    )
    .body;

    assert_eq!("0", string_of(path(&body, "content.text_body")));
    assert_eq!("0", string_of(path(&body, "content.html_body")));
}

#[test]
fn testNamesEqualToZero() {
    let body = exchange(
        |client| v2("aha-sk-foo", "ACCOUNT_ID", Some(client)),
        zero_names(),
        None,
        ("{}", 200),
    )
    .body;

    assert_json(
        r#"{"email":"foo@example.com","name":"0"}"#,
        path(&body, "from"),
    );
    assert_json(
        r#"[{"email":"bar@example.com","name":"0"}]"#,
        path(&body, "recipients"),
    );
}
