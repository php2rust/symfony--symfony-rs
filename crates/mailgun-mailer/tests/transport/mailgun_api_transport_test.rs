//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Tests\Transport\MailgunApiTransportTest.php.
//!
//! Upstream: symfony/mailgun-mailer Tests/Transport/MailgunApiTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mailgun_mailer::transport::MailgunApiTransport;
use rstest::rstest;
use symfony_http_client::mock_http_client::Returned;
use symfony_http_client::response::MockResponse;
use symfony_mailer::header::{MetadataHeader, TagHeader, TrackingHeader};
use symfony_mailer::test::api::{
    assert_error_without_message, at, callback_client, json_response, string_of, template_email,
    tracked_email, zero_bodies,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::multipart::form_data_part::{FormKey, FormValue};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

use super::has_header;

const HTTP_TRANSPORT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\HttpTransportException";

fn transport(region: Option<&str>, client: Option<SharedHttpClient>) -> MailgunApiTransport {
    MailgunApiTransport::new("ACCESS_KEY", "symfony", region, client, None, None)
        .expect("transport")
}

fn domain_transport(region: Option<&str>) -> MailgunApiTransport {
    MailgunApiTransport::new("ACCESS_KEY", "DOMAIN", region, None, None, None).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// `new Envelope($sender, [new Address('bob@system.com')])`.
fn envelope(sender: Address) -> EnvelopeRef {
    EnvelopeRef::new(Envelope::new(sender, vec![address("bob@system.com", "")]).expect("envelope"))
}

/// `getPayload()` through `ReflectionMethod`, with the sender
/// `alice@system.com`.
fn payload(email: &mut Email) -> Vec<(FormKey, FormValue)> {
    MailgunApiTransport::get_payload(email, &envelope(address("alice@system.com", "")))
        .expect("payload")
}

/// `$payload[$key]`.
fn field(payload: &[(FormKey, FormValue)], key: impl Into<FormKey>) -> Option<&FormValue> {
    let key = key.into();
    payload.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
}

/// `$payload[$key]` as a string.
fn string_field(payload: &[(FormKey, FormValue)], key: &str) -> Option<String> {
    match field(payload, key) {
        Some(FormValue::String(value)) => Some(String::from_utf8_lossy(value).into_owned()),
        _ => None,
    }
}

/// `$payload[$index]['o:tag']`.
fn tag(payload: &[(FormKey, FormValue)], index: i64) -> Option<String> {
    match field(payload, index) {
        Some(FormValue::Array(entries)) => entries.iter().find_map(|(k, v)| match (k, v) {
            (FormKey::String(k), FormValue::String(v)) if k == b"o:tag" => {
                Some(String::from_utf8_lossy(v).into_owned())
            }
            _ => None,
        }),
        _ => None,
    }
}

/// The mail of the send tests, without a body.
fn hello_mail() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail
}

/// `hello_mail()` with the text `Hello There!`.
fn hello_text_mail() -> Email {
    let mut mail = hello_mail();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    mail
}

/// `new JsonMockResponse(['id' => $id], ['http_code' => 200])`.
fn id_response(id: &str) -> Returned {
    let mut body = PhpArray::new();
    body.insert("id", Value::from(id));
    json_response(&Value::Array(body), 200)
}

/// The request body a send of `mail` posts, and the message id.
fn sent_body(mail: Email) -> (String, String) {
    let content = Arc::new(Mutex::new(String::new()));
    let seen = Arc::clone(&content);
    let client = callback_client(move |_, _, options| {
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = string_of(at(options, "body"));
        id_response("foobar")
    });
    let message = transport(Some("us-east-1"), Some(client))
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message");
    let content = content
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    (content, message.get_message_id().to_owned())
}

/// An inline `image/png` part.
fn inline_part(body: &str, filename: &str) -> DataPart {
    let mut part =
        DataPart::new(body, Some(filename.as_bytes()), Some("image/png"), None).expect("part");
    part.as_inline();
    part
}

#[rstest]
#[case::default(domain_transport(None), "mailgun+api://api.mailgun.net?domain=DOMAIN")]
#[case::region(
    domain_transport(Some("us-east-1")),
    "mailgun+api://api.us-east-1.mailgun.net?domain=DOMAIN"
)]
#[case::host(
    domain_transport(None).set_host(Some("example.com")),
    "mailgun+api://example.com?domain=DOMAIN"
)]
#[case::host_port(
    domain_transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "mailgun+api://example.com:99?domain=DOMAIN"
)]
fn testToString(#[case] transport: MailgunApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCustomHeader() {
    let json = "{\"foo\":\"bar\"}";
    let delivery_time = DateTimeImmutable::new("2020-03-20 13:01:00", Some(&DateTimeZone::utc()))
        .expect("date")
        .format("D, d M Y H:i:s O");

    let mut email = Email::new(None, None);
    let sender = address("alice@system.com", "");
    let sender_string = String::from_utf8(sender.to_string().expect("sender")).expect("UTF-8");
    let headers = email.get_headers_mut();
    for (name, value) in [
        ("h:Sender", sender_string.as_str()),
        ("h:X-Mailgun-Variables", json),
        ("h:foo", "foo-value"),
        ("t:text", "text-value"),
        ("o:deliverytime", &delivery_time),
        ("v:version", "version-value"),
        ("recipient-variables", "recipient-variables-value"),
        ("amp-html", "amp-html-value"),
    ] {
        headers.add_text_header(name, value).expect("header");
    }

    let payload = MailgunApiTransport::get_payload(&mut email, &envelope(sender)).expect("payload");

    assert_eq!(
        [
            Some(json.to_owned()),
            Some(sender_string),
            Some("foo-value".to_owned()),
            Some("text-value".to_owned()),
            Some(delivery_time),
            Some("version-value".to_owned()),
            Some("recipient-variables-value".to_owned()),
            Some("amp-html-value".to_owned()),
        ],
        [
            "h:X-Mailgun-Variables",
            "h:Sender",
            "h:foo",
            "t:text",
            "o:deliverytime",
            "v:version",
            "recipient-variables",
            "amp-html",
        ]
        .map(|key| string_field(&payload, key))
    );
}

#[test]
fn testPrefixHeaderWithH() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("h:bar", "bar-value")
        .expect("header");

    let payload = payload(&mut email);

    // We should prefix headers with "h:" to keep BC
    assert_eq!(
        Some("bar-value".to_owned()),
        string_field(&payload, "h:bar")
    );
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!(
            "https://api.us-east-1.mailgun.net:8984/v3/symfony/messages",
            url
        );
        assert!(has_header(options, "Basic YXBpOkFDQ0VTU19LRVk="));

        let content = string_of(at(options, "body"));
        assert!(content.contains("Hello!"));
        assert!(content.contains("\"Saif Eddin\" <saif.gmati@symfony.com>"));
        assert!(content.contains("\"Fabien\" <fabpot@symfony.com>"));
        assert!(content.contains("Hello There!"));

        id_response("foobar")
    });
    let transport = transport(Some("us-east-1"), Some(client)).set_port(Some(8984));

    let message = transport
        .send(&SharedMessage::new(hello_text_mail()), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testSendWithMultipleTagHeaders() {
    let client =
        callback_client(|_, _, options| {
            let content = string_of(at(options, "body"));
            assert!(content.contains(
                "Content-Disposition: form-data; name=\"o:tag\"\r\n\r\npassword-reset\r\n"
            ));
            assert!(content.contains(
                "Content-Disposition: form-data; name=\"o:tag\"\r\n\r\nproduct-name\r\n"
            ));

            id_response("foobar2")
        });
    let transport = transport(Some("us-east-1"), Some(client));

    let mut mail = hello_text_mail();
    mail.get_headers_mut()
        .add(TagHeader::create("password-reset").expect("tag"))
        .expect("header")
        .add(TagHeader::create("product-name").expect("tag"))
        .expect("header");

    let message = transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar2", message.get_message_id());
}

#[test]
fn testSendWithInlineAttachmentsSharingANamePrefix() {
    let mut mail = hello_mail();
    mail.html(
        Some(Body::from("<img src=\"cid:a/b\"><img src=\"cid:a/b/c\">")),
        "utf-8",
    )
    .expect("html");
    mail.add_part(inline_part("image", "a/b"));
    mail.add_part(inline_part("nested-image", "a/b/c"));

    let (content, id) = sent_body(mail);

    assert!(content.contains("name=\"inline[0]\"; filename=\"b\"\r\n"));
    assert!(content.contains("name=\"inline[1]\"; filename=\"c\"\r\n"));
    assert!(content.contains("\r\n\r\n<img src=\"cid:b\"><img src=\"cid:c\">\r\n"));
    assert_eq!("foobar", id);
}

#[test]
fn testSendWithInlineAttachmentsReferencedByContentId() {
    let part = inline_part("image", "@images/logo.png");
    let cid = part.get_content_id().expect("cid");

    let mut mail = hello_mail();
    mail.html(
        Some(Body::from(format!("<img src=\"cid:{cid}\">"))),
        "utf-8",
    )
    .expect("html");
    mail.add_part(part);

    let (content, id) = sent_body(mail);

    assert!(content.contains("name=\"inline[0]\"; filename=\"logo.png\"\r\n"));
    assert!(content.contains("\r\n\r\n<img src=\"cid:logo.png\">\r\n"));
    assert_eq!("foobar", id);
}

#[rstest]
#[case::double_quote("logo\" width=\"1.png")]
#[case::single_quote("logo' width='1.png")]
#[case::space("logo width=1.png")]
#[case::tab("logo\twidth=1.png")]
#[case::angle_brackets("logo><b>.png")]
#[case::backtick("logo`.png")]
#[case::directory("images/logo 1.png")]
fn testSendWithInlineAttachmentsReferencedByContentIdKeepsTheMarkup(#[case] name: &str) {
    let part = inline_part("image", name);
    let content_id = part.get_content_id().expect("cid");
    let mut mail = hello_mail();
    mail.html(
        Some(Body::from(format!(
            "<img src=\"cid:{content_id}\" alt=logo>"
        ))),
        "utf-8",
    )
    .expect("html");
    mail.add_part(part);

    let (content, _) = sent_body(mail);

    assert!(content.contains(&format!(
        "name=\"inline[0]\"; filename=\"{content_id}\"\r\n"
    )));
    assert!(content.contains(&format!(
        "\r\n\r\n<img src=\"cid:{content_id}\" alt=logo>\r\n"
    )));
}

#[test]
fn testSendWithInlineAttachmentsReferencedByANameWithSpaces() {
    let mut mail = hello_mail();
    mail.html(
        Some(Body::from("<img src=\"cid:images/my logo.png\">")),
        "utf-8",
    )
    .expect("html");
    mail.add_part(inline_part("image", "images/my logo.png"));

    let (content, _) = sent_body(mail);

    assert!(content.contains("name=\"inline[0]\"; filename=\"my logo.png\"\r\n"));
    assert!(content.contains("\r\n\r\n<img src=\"cid:my logo.png\">\r\n"));
}

/// The `HttpTransportException` message of a send to `us` on port 8984
/// whose answer is `response`.
fn send_error(response: impl Fn() -> Returned + Send + Sync + 'static) -> String {
    let client = callback_client(move |method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://api.mailgun.net:8984/v3/symfony/messages", url);
        assert!(has_header(
            options,
            "Authorization: Basic YXBpOkFDQ0VTU19LRVk="
        ));
        response()
    });
    let error = transport(Some("us"), Some(client))
        .set_port(Some(8984))
        .send(&SharedMessage::new(hello_text_mail()), None)
        .expect_err("an HttpTransportException");
    assert!(error.is_a(HTTP_TRANSPORT_EXCEPTION));
    error.message().to_string()
}

#[test]
fn testSendThrowsForErrorResponse() {
    let message = send_error(|| {
        let mut body = PhpArray::new();
        body.insert("message", Value::from("i'm a teapot"));
        json_response(&Value::Array(body), 418)
    });

    assert!(message.contains("Unable to send an email: i'm a teapot (code 418)."));
}

#[test]
fn testSendThrowsForErrorResponseWithContentTypeTextHtml() {
    // NOTE: Mailgun API does this even if "Accept" request header value is "application/json".
    let message = send_error(|| {
        let mut headers = PhpArray::new();
        headers.insert("content-type", Value::from("text/html"));
        let mut info = PhpArray::new();
        info.insert("http_code", Value::from(401));
        info.insert("response_headers", Value::Array(headers));
        Returned::from(MockResponse::new("Forbidden", info))
    });

    assert!(message.contains("Unable to send an email: Forbidden (code 401)."));
}

#[test]
fn testTagAndMetadataHeaders() {
    let json = "{\"foo\":\"bar\"}";
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("h:X-Mailgun-Variables", json)
        .expect("header")
        .add_text_header("Custom-Header", "value")
        .expect("header")
        .add(TagHeader::create("password-reset").expect("tag"))
        .expect("header")
        .add(TagHeader::create("product-name").expect("tag"))
        .expect("header")
        .add(MetadataHeader::create("Color", "blue").expect("metadata"))
        .expect("header")
        .add(MetadataHeader::create("Client-ID", "12345").expect("metadata"))
        .expect("header");

    let payload = payload(&mut email);

    assert_eq!(
        [
            Some(json.to_owned()),
            Some("value".to_owned()),
            Some("password-reset".to_owned()),
            Some("product-name".to_owned()),
            Some("blue".to_owned()),
            Some("12345".to_owned()),
        ],
        [
            string_field(&payload, "h:X-Mailgun-Variables"),
            string_field(&payload, "h:Custom-Header"),
            tag(&payload, 0),
            tag(&payload, 1),
            string_field(&payload, "v:Color"),
            string_field(&payload, "v:Client-ID"),
        ]
    );
}

#[test]
fn testEnvelopeSenderHeaderIsCorrectlyEncoded() {
    let mut email = Email::new(None, None);
    let envelope = envelope(address("alice@system.com", "Žluťoučký Kůň"));

    let payload = MailgunApiTransport::get_payload(&mut email, &envelope).expect("payload");

    assert_eq!(
        Some(
            "=?utf-8?Q?=C5=BDlu=C5=A5ou=C4=8Dk=C3=BD_K=C5=AF=C5=88?= <alice@system.com>".to_owned()
        ),
        string_field(&payload, "h:Sender")
    );
}

#[test]
fn testRemoteTemplate() {
    let payload = payload(&mut template_email(
        "order-confirmation",
        r#"{"firstName": "Fabien"}"#,
    ));

    assert_eq!(
        Some("order-confirmation"),
        string_field(&payload, "template").as_deref()
    );
    assert_eq!(
        Some("{\"firstName\":\"Fabien\"}"),
        string_field(&payload, "t:variables").as_deref()
    );
    for key in ["subject", "text", "html"] {
        assert!(field(&payload, key).is_none());
    }
}

#[test]
fn testRemoteTemplateWithSubject() {
    let mut email = template_email("order-confirmation", "[]");
    email.subject("Hello!").expect("subject");

    let payload = payload(&mut email);

    assert_eq!(Some("Hello!"), string_field(&payload, "subject").as_deref());
    assert_eq!(
        Some("order-confirmation"),
        string_field(&payload, "template").as_deref()
    );
    assert!(field(&payload, "t:variables").is_none());
}

#[test]
fn testDeprecatedTemplateHeader() {
    let mut email = Email::new(None, None);
    email.subject("Hello!").expect("subject");
    email
        .get_headers_mut()
        .add_text_header("template", "order-confirmation")
        .expect("header");

    let (payload, deprecations) = symfony_deprecation_contracts::collect(|| payload(&mut email));

    assert_eq!(
        vec![
            "Since symfony/mailgun-mailer 8.2: Using the \"template\" email header to select a Mailgun template is deprecated, use a \"Symfony\\Component\\Mailer\\RemoteTemplateEmail\" instead.".to_owned()
        ],
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        Some("order-confirmation"),
        string_field(&payload, "template").as_deref()
    );
}

/// The texts of `o:tracking-opens` and `o:tracking-clicks`.
fn tracking(email: &mut Email) -> [Option<String>; 2] {
    let payload = payload(email);
    ["o:tracking-opens", "o:tracking-clicks"].map(|key| string_field(&payload, key))
}

#[test]
fn testTrackingHeader() {
    for (flag, text) in [(true, "yes"), (false, "no")] {
        assert_eq!(
            [Some(text.to_owned()), Some(text.to_owned())],
            tracking(&mut tracked_email(Some(flag), Some(flag)))
        );
    }
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    assert_eq!(
        [Some("no".to_owned()), None],
        tracking(&mut tracked_email(Some(false), None))
    );
}

#[test]
fn testExplicitMailgunTrackingHeaderOverridesTrackingHeaderRegardlessOfOrder() {
    let mut tracking_header_first = tracked_email(Some(true), Some(true));
    tracking_header_first
        .get_headers_mut()
        .add_text_header("o:tracking-clicks", "no")
        .expect("header");
    let mut native_header_first = Email::new(None, None);
    native_header_first
        .get_headers_mut()
        .add_text_header("o:tracking-clicks", "no")
        .expect("header")
        .add(TrackingHeader::create(Some(true), Some(true)).expect("tracking"))
        .expect("header");

    for mut email in [tracking_header_first, native_header_first] {
        assert_eq!(
            [Some("yes".to_owned()), Some("no".to_owned())],
            tracking(&mut email)
        );
    }
}

#[test]
fn testPlainTextTrackingHeaderIsResolved() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("X-Track", "opens=false; clicks=default")
        .expect("header");

    assert_eq!([Some("no".to_owned()), None], tracking(&mut email));
    assert!(field(&payload(&mut email), "h:X-Track").is_none());
}

#[test]
fn testSendThrowsForErrorResponseWithoutMessage() {
    assert_error_without_message(
        |client| transport(Some("us"), Some(client)),
        r#"Unable to send an email: {"error":"Internal Server Error"} (code 500)."#,
    );
}

#[test]
fn testBodiesEqualToZero() {
    let payload = payload(&mut zero_bodies());

    assert_eq!(Some("0".to_owned()), string_field(&payload, "text"));
    assert_eq!(Some("0".to_owned()), string_field(&payload, "html"));
}
