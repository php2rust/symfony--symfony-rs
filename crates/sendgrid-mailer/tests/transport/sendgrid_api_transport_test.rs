//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Tests\Transport\SendgridApiTransportTest.php.
//!
//! Upstream: symfony/sendgrid-mailer Tests/Transport/SendgridApiTransportTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json};
use php2rs_rustfony_sendgrid_mailer::header::SuppressionGroupHeader;
use php2rs_rustfony_sendgrid_mailer::transport::SendgridApiTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::Returned;
use symfony_http_client::response::MockResponse;
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::{
    assert_error_without_message, assert_json, at, callback_client, exchange, get, has_key,
    json_body, path, strings_of, template_email, tracked_email, zero_names,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn transport(region: Option<&str>) -> SendgridApiTransport {
    SendgridApiTransport::new("KEY", None, None, None, region.map(ToOwned::to_owned))
        .expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

fn envelope(sender: &str, recipient: &str) -> EnvelopeRef {
    EnvelopeRef::new(
        Envelope::new(address(sender, ""), vec![address(recipient, "")]).expect("envelope"),
    )
}

/// `new Envelope(new Address('alice@system.com'), [new
/// Address('bob@system.com')])`.
fn alice_bob() -> EnvelopeRef {
    envelope("alice@system.com", "bob@system.com")
}

/// `getPayload()` of an `ACCESS_KEY` transport, through `ReflectionMethod`.
fn payload(email: &Email, envelope: &EnvelopeRef) -> PhpArray {
    SendgridApiTransport::get_payload(email, envelope).expect("payload")
}

/// `json_decode($json, true)`.
fn decoded(json: &str) -> Value {
    json::decode_assoc(json.as_bytes(), 512, false).expect("JSON")
}

/// A send of `email` whose request must be a POST of `expected_json`
/// (PHPUnit's equality) with the bearer `foo`; the answer is a 202 with
/// `x-message-id: 1`.
fn send_expecting(email: Email, expected_json: &'static str) {
    let requests = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&requests);
    let client = callback_client(move |method, url, options| {
        seen.fetch_add(1, Ordering::SeqCst);
        assert_eq!("POST", method);
        assert_eq!("https://api.sendgrid.com/v3/mail/send", url);
        assert!(phpunit_equals(
            &decoded(expected_json),
            &Value::Array(json_body(options))
        ));
        assert!(
            strings_of(at(options, "headers"))
                .iter()
                .any(|line| line == "Authorization: Bearer foo")
        );

        let mut headers = PhpArray::new();
        headers.insert("x-message-id", Value::from("1"));
        let mut info = PhpArray::new();
        info.insert("http_code", Value::from(202));
        info.insert("response_headers", Value::Array(headers));
        Returned::from(MockResponse::new("", info))
    });

    let sent = SendgridApiTransport::new("foo", Some(client), None, None, None)
        .expect("transport")
        .send(&SharedMessage::new(email), None)
        .expect("sent")
        .expect("a message");

    assert_eq!(1, requests.load(Ordering::SeqCst));
    assert_eq!("1", sent.get_message_id());
}

#[rstest]
#[case::default(transport(None), "sendgrid+api://api.sendgrid.com")]
#[case::eu(transport(Some("eu")), "sendgrid+api://api.eu.sendgrid.com")]
#[case::global(transport(Some("global")), "sendgrid+api://api.sendgrid.com")]
#[case::host(transport(None).set_host(Some("example.com")), "sendgrid+api://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "sendgrid+api://example.com:99"
)]
fn testToString(#[case] transport: SendgridApiTransport, #[case] expected: &str) {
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
    email.bcc([address("baz@example.com", "")]).expect("bcc");
    email
        .text(Some(Body::from("content")), "utf-8")
        .expect("text");

    send_expecting(
        email,
        r#"{"personalizations":[{"to":[{"email":"bar@example.com","name":"Mr. Recipient"}],"subject":null,"bcc":[{"email":"baz@example.com"}]}],"from":{"email":"foo@example.com","name":"Ms. Foo Bar"},"content":[{"type":"text/plain","value":"content"}]}"#,
    );
}

#[test]
fn testLineBreaksInEncodedAttachment() {
    let mut email = Email::new(None, None);
    email.from([address("foo@example.com", "")]).expect("from");
    email.to([address("bar@example.com", "")]).expect("to");
    // even if content doesn't include new lines, the base64 encoding performed later may add them
    email.add_part(
        DataPart::new(
            "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod",
            Some(b"lorem.txt".as_slice()),
            None,
            None,
        )
        .expect("part"),
    );

    send_expecting(
        email,
        r#"{"personalizations":[{"to":[{"email":"bar@example.com"}],"subject":null}],"from":{"email":"foo@example.com"},"content":[],"attachments":[{"content":"TG9yZW0gaXBzdW0gZG9sb3Igc2l0IGFtZXQsIGNvbnNlY3RldHVyIGFkaXBpc2NpbmcgZWxpdCwgc2VkIGRvIGVpdXNtb2Q=","filename":"lorem.txt","type":"application/octet-stream","disposition":"attachment"}]}"#,
    );
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    let payload = payload(&email, &alice_bob());

    let headers = at(&payload, "headers");
    let Value::Array(list) = headers else {
        panic!("headers is an array");
    };
    assert!(list.contains_key(&Key::from("foo")));
    assert_eq!(&Value::from("bar"), get(headers, "foo"));
}

#[test]
fn testReplyTo() {
    let (from, to, reply_to) = ("from@example.com", "to@example.com", "replyto@example.com");
    let mut email = Email::new(None, None);
    email.from([address(from, "")]).expect("from");
    email.to([address(to, "")]).expect("to");
    email.reply_to([address(reply_to, "")]).expect("reply to");
    email
        .text(Some(Body::from("content")), "utf-8")
        .expect("text");

    let payload = payload(&email, &envelope(from, to));

    assert!(Value::from(from).identical(get(at(&payload, "from"), "email")));
    assert!(Value::from(reply_to).identical(get(at(&payload, "reply_to"), "email")));
}

#[test]
fn testEnvelopeSenderAndRecipients() {
    let (from, to) = ("from@example.com", "to@example.com");
    let (envelope_from, envelope_to) = ("envelopefrom@example.com", "envelopeto@example.com");
    let mut email = Email::new(None, None);
    email.from([address(from, "")]).expect("from");
    email.to([address(to, "")]).expect("to");
    email.cc([address("cc@example.com", "")]).expect("cc");
    email.bcc([address("bcc@example.com", "")]).expect("bcc");
    email
        .text(Some(Body::from("content")), "utf-8")
        .expect("text");

    let payload = payload(&email, &envelope(envelope_from, envelope_to));

    assert!(Value::from(envelope_from).identical(get(at(&payload, "from"), "email")));
    let recipients = get(get(at(&payload, "personalizations"), 0), "to");
    let Value::Array(list) = recipients else {
        panic!("to is an array");
    };
    assert_eq!(1, list.len());
    assert!(Value::from(envelope_to).identical(get(get(recipients, 0), "email")));
}

#[test]
fn testTagAndMetadataHeaders() {
    let mut email = Email::new(None, None);
    let headers = email.get_headers_mut();
    headers
        .add(TagHeader::create("category-one").expect("tag"))
        .expect("add");
    headers
        .add(MetadataHeader::create("Color", "blue").expect("metadata"))
        .expect("add");
    headers
        .add(MetadataHeader::create("Client-ID", "12345").expect("metadata"))
        .expect("add");

    let payload = payload(&email, &alice_bob());

    assert!(decoded(r#"["category-one"]"#).identical(at(&payload, "categories")));
    let custom_args = get(get(at(&payload, "personalizations"), 0), "custom_args");
    let Value::Array(list) = custom_args else {
        panic!("custom_args is an array");
    };
    assert_eq!(2, list.len());
    assert!(Value::from("blue").identical(get(custom_args, "Color")));
    assert!(Value::from("12345").identical(get(custom_args, "Client-ID")));
}

/// The attachments of a mail with one inline `text.txt` part whose
/// Content-ID is `content_id`.
fn inline_attachments(content_id: Option<&str>) -> Value {
    let mut image_part =
        DataPart::new("text-contents", Some(b"text.txt".as_slice()), None, None).expect("part");
    image_part.as_inline();
    if let Some(content_id) = content_id {
        image_part.set_content_id(content_id).expect("content id");
    }
    let mut email = Email::new(None, None);
    email.add_part(image_part);

    let payload = payload(&email, &alice_bob());

    let attachments = at(&payload, "attachments").clone();
    let Value::Array(list) = &attachments else {
        panic!("attachments is an array");
    };
    assert_eq!(1, list.len());
    attachments
}

#[test]
fn testInlineWithCustomContentId() {
    let attachments = inline_attachments(Some("content-identifier@symfony"));

    assert!(
        Value::from("content-identifier@symfony")
            .identical(get(get(&attachments, 0), "content_id"))
    );
}

#[test]
fn testInlineWithoutCustomContentId() {
    let attachments = inline_attachments(None);

    assert!(Value::from("text.txt").identical(get(get(&attachments, 0), "content_id")));
}

#[test]
fn testWithSuppressionGroup() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(SuppressionGroupHeader::create(1, &[1, 2, 3, 4, 5]).expect("header"))
        .expect("add");

    let payload = payload(&email, &alice_bob());

    let asm = at(&payload, "asm");
    assert!(!get(asm, "group_id").is_null());
    let Value::Array(groups) = get(asm, "groups_to_display") else {
        panic!("groups_to_display is an array");
    };
    assert_eq!(5, groups.len());
    assert!(decoded("[1,2,3,4,5]").identical(get(asm, "groups_to_display")));
}

#[test]
fn testSendAtHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_date_header(
            "Send-At",
            DateTimeImmutable::new(
                "2025-05-07 16:00:00",
                Some(&DateTimeZone::new("Europe/Paris").expect("zone")),
            )
            .expect("date"),
        )
        .expect("header");

    let payload = payload(&email, &alice_bob());

    assert!(Value::from(1_746_626_400).identical(at(&payload, "send_at")));
    assert!(email.get_headers().has("Send-At"));
}

#[test]
fn testRemoteTemplate() {
    let payload = Value::Array(payload(
        &template_email("d-12345", r#"{"firstName": "Fabien"}"#),
        &alice_bob(),
    ));

    assert_eq!(&Value::from("d-12345"), get(&payload, "template_id"));
    let personalization = path(&payload, "personalizations.0");
    assert_eq!(
        &decoded(r#"{"firstName": "Fabien"}"#),
        get(personalization, "dynamic_template_data")
    );
    assert!(!has_key(&payload, "content"));
    assert!(!has_key(personalization, "subject"));
}

#[test]
fn testTrackingHeader() {
    for flag in [true, false] {
        let payload = Value::Array(payload(
            &tracked_email(Some(flag), Some(flag)),
            &alice_bob(),
        ));

        for setting in [
            "open_tracking.enable",
            "click_tracking.enable",
            "click_tracking.enable_text",
        ] {
            assert_eq!(
                &Value::Bool(flag),
                path(&payload, &format!("tracking_settings.{setting}"))
            );
        }
    }
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    let payload = Value::Array(payload(&tracked_email(Some(false), None), &alice_bob()));

    assert_eq!(
        &Value::Bool(false),
        path(&payload, "tracking_settings.open_tracking.enable")
    );
    assert!(!has_key(
        get(&payload, "tracking_settings"),
        "click_tracking"
    ));
}

#[test]
fn testTrackingHeaderIsNotForwardedAsCustomHeader() {
    let payload = Value::Array(payload(
        &tracked_email(Some(true), Some(true)),
        &alice_bob(),
    ));

    assert!(!has_key(&payload, "headers"));
}

#[test]
fn testSendThrowsForErrorResponseWithoutErrors() {
    assert_error_without_message(
        |client| {
            SendgridApiTransport::new("KEY", Some(client), None, None, None).expect("transport")
        },
        r#"Unable to send an email: {"error":"Internal Server Error"} (code 500)."#,
    );
}

#[test]
fn testNamesEqualToZero() {
    let body = exchange(
        |client| {
            SendgridApiTransport::new("KEY", Some(client), None, None, None).expect("transport")
        },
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
        path(&body, "personalizations.0.to"),
    );
}
