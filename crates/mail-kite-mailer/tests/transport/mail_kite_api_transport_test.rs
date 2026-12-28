//! Port of Symfony\Component\Mailer\Bridge\MailKite\Tests\Transport\MailKiteApiTransportTest.php.
//!
//! Upstream: symfony/mail-kite-mailer Tests/Transport/MailKiteApiTransportTest.php

use php2rs_rustfony_mail_kite_mailer::transport::MailKiteApiTransport;
use rstest::rstest;
use symfony_mailer::test::api::{
    Exchange, envelope, exchange, has_key, mail, path, string_of, strings_of,
};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

const QUEUED: (&str, i64) = (r#"{"id":"msg_1234","status":"queued"}"#, 202);

fn transport(client: Option<SharedHttpClient>) -> MailKiteApiTransport {
    MailKiteApiTransport::new("KEY", client, None, None).expect("transport")
}

fn send(email: Email) -> Exchange {
    exchange(|client| transport(Some(client)), email, None, QUEUED)
}

/// `(new Email())->from('foo@example.com')->to('bar@example.com')
/// ->subject('An email')->text('Test email body')`.
fn email() -> Email {
    let mut email = mail("foo@example.com", &["bar@example.com"]);
    email
        .subject("An email")
        .expect("subject")
        .text(Some(Body::from("Test email body")), "utf-8")
        .expect("text");
    email
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

#[rstest]
#[case::default(transport(None), "mailkite+api://api.mailkite.dev")]
#[case::host(transport(None).set_host(Some("example.com")), "mailkite+api://example.com")]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "mailkite+api://example.com:99"
)]
fn testToString(#[case] transport: MailKiteApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let mut email = email();
    email
        .from([address("foo@example.com", "Ms. Foo Bar")])
        .expect("from")
        .to([address("bar@example.com", "Mr. Recipient")])
        .expect("to")
        .cc(["cc@example.com"])
        .expect("cc")
        .bcc(["baz@example.com"])
        .expect("bcc")
        .reply_to([address("reply@example.com", "Ms. Reply")])
        .expect("reply-to")
        .html(
            Some(Body::from(
                "<html lang=\"en\"><body><p>Test email body</p></body></html>",
            )),
            "utf-8",
        )
        .expect("html");
    email
        .get_headers_mut()
        .add_text_header("X-Tag", "welcome")
        .expect("header");

    let sent = send(email);

    assert_eq!("POST", sent.method);
    assert_eq!("https://api.mailkite.dev/v1/send", sent.url);
    assert!(
        sent.headers()
            .contains(&"Authorization: Bearer KEY".to_owned())
    );
    let string = |key| string_of(path(&sent.body, key));
    let strings = |key| strings_of(path(&sent.body, key));
    assert_eq!("\"Ms. Foo Bar\" <foo@example.com>", string("from"));
    assert_eq!(vec!["\"Mr. Recipient\" <bar@example.com>"], strings("to"));
    assert_eq!(vec!["cc@example.com"], strings("cc"));
    assert_eq!(vec!["baz@example.com"], strings("bcc"));
    assert_eq!("\"Ms. Reply\" <reply@example.com>", string("replyTo"));
    assert_eq!("An email", string("subject"));
    assert_eq!("Test email body", string("text"));
    assert!(string("html").contains("Test email body"));
    assert_eq!("welcome", string("headers.X-Tag"));
    assert_eq!("msg_1234", sent.message_id());
}

#[test]
fn testSendWithAttachment() {
    let mut email = email();
    email
        .attach("some text", Some(b"notes.txt"), Some("text/plain"))
        .expect("attach");

    let sent = send(email);

    assert!(sent.sent.is_ok());
    let string = |key| string_of(path(&sent.body, key));
    assert_eq!("notes.txt", string("attachments.0.filename"));
    assert_eq!("text/plain", string("attachments.0.contentType"));
    assert_eq!("c29tZSB0ZXh0", string("attachments.0.content"));
    assert!(path(&sent.body, "attachments.1").is_null());
}

#[test]
fn testSendWithInlineAttachmentThrows() {
    let mut email = mail("foo@example.com", &["bar@example.com"]);
    email
        .subject("An email")
        .expect("subject")
        .html(
            Some(Body::from(
                "<html lang=\"en\"><body><img src=\"cid:logo\"></body></html>",
            )),
            "utf-8",
        )
        .expect("html");
    let mut part =
        DataPart::new("image-bytes", Some(b"logo"), Some("image/png"), None).expect("part");
    part.as_inline();
    email.add_part(part);

    let error = send(email).sent.expect_err("a TransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .contains("MailKite does not support inline (cid-embedded) attachments")
    );
}

#[test]
fn testSendWithSeveralReplyToAddresses() {
    let mut email = email();
    email
        .reply_to(["one@example.com", "two@example.com"])
        .expect("reply-to");

    let sent = send(email);

    assert!(sent.sent.is_ok());
    assert!(!has_key(&sent.body, "replyTo"));
    assert_eq!(
        "one@example.com, two@example.com",
        string_of(path(&sent.body, "headers.Reply-To"))
    );
}

#[test]
fn testSendWithCustomEnvelopeSender() {
    let envelope = envelope("sender@example.com", &["envelope@example.com"]);

    let sent = exchange(
        |client| transport(Some(client)),
        email(),
        Some(&envelope),
        QUEUED,
    );

    assert!(sent.sent.is_ok());
    assert_eq!("sender@example.com", string_of(path(&sent.body, "from")));
    assert_eq!(
        vec!["envelope@example.com"],
        strings_of(path(&sent.body, "to"))
    );
}

#[test]
fn testSendThrowsForErrorResponse() {
    let sent = exchange(
        |client| transport(Some(client)),
        email(),
        None,
        (r#"{"error":"domain not verified"}"#, 403),
    );

    let error = sent.sent.expect_err("an HttpTransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!(
        "Unable to send an email: domain not verified (code 403).",
        error.message()
    );
}
