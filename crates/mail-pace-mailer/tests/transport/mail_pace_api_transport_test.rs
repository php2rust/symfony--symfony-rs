//! Port of Symfony\Component\Mailer\Bridge\MailPace\Tests\Transport\MailPaceApiTransportTest.php.
//!
//! Upstream: symfony/mail-pace-mailer Tests/Transport/MailPaceApiTransportTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mail_pace_mailer::transport::MailPaceApiTransport;
use rstest::rstest;
use symfony_http_client::MockResponse;
use symfony_http_client::mock_http_client::Returned;
use symfony_mailer::header::TagHeader;
use symfony_mailer::test::api::{
    at, callback_client, get, header_line, json_body, json_response, string_of, strings_of,
};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn transport(client: Option<SharedHttpClient>) -> MailPaceApiTransport {
    MailPaceApiTransport::new("KEY", client, None, None).expect("transport")
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

/// `new Envelope(new Address('alice@system.com'), [new Address('bob@system.com')])`.
fn envelope() -> EnvelopeRef {
    EnvelopeRef::new(
        Envelope::new(
            address("alice@system.com", ""),
            vec![address("bob@system.com", "")],
        )
        .expect("envelope"),
    )
}

fn hello_email() -> Email {
    let mut mail = Email::new(None, None);
    mail.subject("Hello!").expect("subject");
    mail.to([address("saif.gmati@symfony.com", "Saif Eddin")])
        .expect("to");
    mail.from([address("fabpot@symfony.com", "Fabien")])
        .expect("from");
    mail
}

fn foobar_response() -> Returned {
    let mut response = PhpArray::new();
    response.insert("id", Value::from("foobar"));
    response.insert("status", Value::from("pending"));
    json_response(&Value::Array(response), 200)
}

#[rstest]
#[case::default(transport(None), "mailpace+api://app.mailpace.com/api/v1")]
#[case::host(transport(None).set_host(Some("example.com")), "mailpace+api://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "mailpace+api://example.com:99"
)]
fn testToString(#[case] transport: MailPaceApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    let payload = MailPaceApiTransport::get_payload(&email, &envelope()).expect("payload");

    let headers = at(&payload, "Headers");
    assert_eq!(1, strings_of(headers).len());
    let mut expected = PhpArray::new();
    expected.insert("Name", Value::from("foo"));
    expected.insert("Value", Value::from("bar"));
    assert_eq!(&Value::Array(expected), get(headers, 0));
}

#[test]
fn testSend() {
    let client = callback_client(|method, url, options| {
        assert_eq!("POST", method);
        assert_eq!("https://app.mailpace.com/api/v1/send", url);
        assert!(
            header_line(options, 1)
                .to_lowercase()
                .contains("mailpace-server-token: key")
        );

        let body = json_body(options);
        assert_eq!(
            "\"Fabien\" <fabpot@symfony.com>",
            string_of(at(&body, "from"))
        );
        assert_eq!(
            "\"Saif Eddin\" <saif.gmati@symfony.com>",
            string_of(at(&body, "to"))
        );
        assert_eq!("Hello!", string_of(at(&body, "subject")));
        assert_eq!("Hello There!", string_of(at(&body, "textbody")));

        foobar_response()
    });

    let transport = transport(Some(client));

    let mut mail = hello_email();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");

    let message = transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

#[test]
fn testSendWithInlineAttachments() {
    let mut image =
        DataPart::new("image", Some(b"logo.png"), Some("image/png"), None).expect("part");
    image.as_inline();
    let cid = image.get_content_id().expect("cid");
    let html = format!("<img src=\"cid:{cid}\"><img src=\"cid:photo.jpg\">");

    let expected_html = html.clone();
    let client = callback_client(move |_, _, options| {
        let body = json_body(options);
        assert_eq!(expected_html, string_of(at(&body, "htmlbody")));
        let attachments = at(&body, "attachments");
        assert_eq!(
            format!("cid:{cid}"),
            string_of(get(get(attachments, 0), "cid"))
        );
        assert_eq!("cid:photo.jpg", string_of(get(get(attachments, 1), "cid")));

        foobar_response()
    });

    let transport = transport(Some(client));

    let mut mail = hello_email();
    mail.html(Some(Body::from(html)), "utf-8").expect("html");
    mail.add_part(image);
    mail.embed("photo", Some(b"photo.jpg"), Some("image/jpeg"))
        .expect("embed");

    let message = transport
        .send(&SharedMessage::new(mail), None)
        .expect("sent")
        .expect("a message");

    assert_eq!("foobar", message.get_message_id());
}

fn send_error(response: Returned) -> String {
    let response = Arc::new(std::sync::Mutex::new(Some(response)));
    let client = callback_client(move |_, _, _| {
        response
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
            .expect("one request")
    });
    let transport = transport(Some(client)).set_port(Some(8984));

    let mut mail = hello_email();
    mail.text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");

    let error = transport
        .send(&SharedMessage::new(mail), None)
        .expect_err("an HttpTransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    error.message().to_owned()
}

#[test]
fn testSendThrowsForErrorResponse() {
    let mut response = PhpArray::new();
    response.insert("error", Value::from("i'm a teapot"));

    assert_eq!(
        "Unable to send an email: i'm a teapot (code 418).",
        send_error(json_response(&Value::Array(response), 418))
    );
}

#[test]
fn testSendThrowsForErrorsResponse() {
    let mut errors = PhpArray::new();
    errors.insert(
        "to",
        Value::Array(PhpArray::list([
            Value::from("contains a blocked address"),
            Value::from("number of email addresses exceeds maximum volume"),
        ])),
    );
    errors.insert(
        "attachments.name",
        Value::Array(PhpArray::list([Value::from(
            "Extension file type blocked, see Docs for full list of allowed file types",
        )])),
    );
    let mut response = PhpArray::new();
    response.insert("errors", Value::Array(errors));

    assert_eq!(
        "Unable to send an email: to: contains a blocked address & number of email addresses exceeds maximum volume; attachments.name: Extension file type blocked, see Docs for full list of allowed file types (code 400).",
        send_error(json_response(&Value::Array(response), 400))
    );
}

#[test]
fn testSendThrowsForInternalServerErrorResponse() {
    let mut info = PhpArray::new();
    info.insert("http_code", Value::from(500));

    assert_eq!(
        "Unable to send an email:  (code 500).",
        send_error(Returned::from(MockResponse::new("", info)))
    );
}

#[test]
fn testTagAndMetadataHeaders() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(TagHeader::create("password-reset").expect("tag"))
        .expect("add")
        .add(TagHeader::create("2nd-tag").expect("tag"))
        .expect("add");

    let payload = MailPaceApiTransport::get_payload(&email, &envelope()).expect("payload");

    assert!(at(&payload, "Headers").is_null());
    assert_eq!(
        vec!["password-reset", "2nd-tag"],
        strings_of(at(&payload, "tags"))
    );
}
