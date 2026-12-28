//! Port of Symfony\Component\Mailer\Bridge\TurboSmtp\Tests\Transport\TurboSmtpApiTransportTest.php.
//!
//! Upstream: symfony/turbo-smtp-mailer Tests/Transport/TurboSmtpApiTransportTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_turbo_smtp_mailer::transport::TurboSmtpApiTransport;
use rstest::rstest;
use symfony_mailer::EnvelopeRef;
use symfony_mailer::test::api::{Exchange, array, at, envelope, exchange, mail, path, string_of};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn transport(client: Option<SharedHttpClient>) -> TurboSmtpApiTransport {
    TurboSmtpApiTransport::new("KEY", "SECRET", client, None, None).expect("transport")
}

fn send(email: Email, response: (&str, i64)) -> Exchange {
    exchange(|client| transport(Some(client)), email, None, response)
}

const OK: (&str, i64) = (r#"{"message":"OK","mid":42}"#, 200);

/// `->text('content')`.
fn content(mut email: Email) -> Email {
    email
        .text(Some(Body::from("content")), "utf-8")
        .expect("text");
    email
}

fn payload(email: &Email, envelope: &EnvelopeRef) -> PhpArray {
    TurboSmtpApiTransport::get_payload(email, envelope).expect("payload")
}

fn from_to() -> (Email, EnvelopeRef) {
    (
        content(mail("from@example.com", &["to@example.com"])),
        envelope("from@example.com", &["to@example.com"]),
    )
}

fn inline_gif() -> DataPart {
    let mut part =
        DataPart::new("the gif bytes", Some(b"logo.gif"), Some("image/gif"), None).expect("part");
    part.as_inline();
    part
}

#[rstest]
#[case::default(transport(None), "turbosmtp+api://api.turbo-smtp.com")]
#[case::host(
    transport(None).set_host(Some("api.eu.turbo-smtp.com")),
    "turbosmtp+api://api.eu.turbo-smtp.com"
)]
#[case::host_port(
    transport(None).set_host(Some("example.com")).set_port(Some(99)),
    "turbosmtp+api://example.com:99"
)]
fn testToString(#[case] transport: TurboSmtpApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let address = |address: &str, name: &str| Address::new(address, name).expect("address");
    let mut email = Email::new(None, None);
    email
        .from([address("foo@example.com", "Ms. Foo Bar")])
        .expect("from")
        .to([address("bar@example.com", "Mr. Recipient")])
        .expect("to")
        .bcc(["baz@example.com"])
        .expect("bcc")
        .subject("An email")
        .expect("subject")
        .text(Some(Body::from("Test email body")), "utf-8")
        .expect("text")
        .html(
            Some(Body::from(
                "<html lang=\"en\"><body><p>Test email body</p></body></html>",
            )),
            "utf-8",
        )
        .expect("html")
        .reply_to([address("bar2@example.com", "Mr. Recipient")])
        .expect("reply-to");

    let sent = send(email, OK);

    assert_eq!("POST", sent.method);
    assert_eq!("https://api.turbo-smtp.com/api/v2/mail/send", sent.url);
    let headers = sent.headers().join("\n");
    assert!(headers.contains("consumerKey: KEY"));
    assert!(headers.contains("consumerSecret: SECRET"));
    let string = |key| string_of(path(&sent.body, key));
    assert!(string("from").contains("foo@example.com"));
    assert!(string("to").contains("bar@example.com"));
    assert_eq!("An email", string("subject"));
    assert_eq!("Test email body", string("content"));
    assert!(string("html_content").contains("Test email body"));
    assert_eq!("baz@example.com", string("bcc"));
    assert!(string("custom_headers.Reply-To").contains("bar2@example.com"));
    assert_eq!("42", sent.message_id());
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    let payload = payload(&email, &envelope("alice@system.com", &["bob@system.com"]));

    assert_eq!(
        "bar",
        string_of(path(at(&payload, "custom_headers"), "foo"))
    );
}

#[test]
fn testReplyTo() {
    let (mut email, envelope) = from_to();
    email.reply_to(["replyto@example.com"]).expect("reply-to");

    let payload = payload(&email, &envelope);

    assert!(
        string_of(path(at(&payload, "custom_headers"), "Reply-To")).contains("replyto@example.com")
    );
}

#[test]
fn testSendWithAttachments() {
    let (mut email, _) = from_to();
    email
        .subject("An email")
        .expect("subject")
        .attach(
            "the pdf bytes",
            Some(b"report.pdf"),
            Some("application/pdf"),
        )
        .expect("attach")
        .add_part(inline_gif());

    let sent = send(email, OK);

    assert!(sent.sent.is_ok());
    let string = |key| string_of(path(&sent.body, key));
    assert_eq!("report.pdf", string("attachments.0.name"));
    assert_eq!("application/pdf", string("attachments.0.type"));
    assert_eq!("dGhlIHBkZiBieXRlcw==", string("attachments.0.content"));
    assert_eq!("logo.gif", string("attachments.1.name"));
    assert_eq!("image/gif", string("attachments.1.type"));
    assert_eq!("dGhlIGdpZiBieXRlcw==", string("attachments.1.content"));
    assert!(path(&sent.body, "attachments.2").is_null());
}

#[test]
fn testSendWithoutAttachmentsOmitsTheKey() {
    let (email, envelope) = from_to();

    let payload = payload(&email, &envelope);

    assert!(!payload.contains_key(&"attachments".into()));
}

#[test]
fn testInlineImageSetsContentIdAndQualifiesTheCidWithTheSenderDomain() {
    let mut email = mail("sender@example.com", &["to@example.com"]);
    email
        .subject("An email")
        .expect("subject")
        .html(
            Some(Body::from("<p><img src=\"cid:logo.gif\"></p>")),
            "utf-8",
        )
        .expect("html")
        .add_part(inline_gif());

    let payload = payload(&email, &envelope("sender@example.com", &["to@example.com"]));

    // The inline part carries a bare content_id; TurboSMTP appends the sender
    // domain itself.
    assert_eq!(
        "logo.gif",
        string_of(path(at(&payload, "attachments"), "0.content_id"))
    );
    // The cid: reference in the HTML is qualified with the sender domain so it
    // resolves inline.
    assert!(string_of(at(&payload, "html_content")).contains("src=\"cid:logo.gif@example.com\""));
}

#[test]
fn testSendReportsTheErrorsReturnedByTheApi() {
    let (email, _) = from_to();

    let sent = send(
        email,
        (
            r#"{"message":"error","errors":["recipient address is not valid","quota exceeded"]}"#,
            400,
        ),
    );

    let error = sent.sent.expect_err("an HttpTransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!(
        "Unable to send an email: recipient address is not valid, quota exceeded (code 400).",
        error.message()
    );
}

#[test]
fn testTechnicalHeadersAreNotForwarded() {
    let (mut email, envelope) = from_to();
    email
        .get_headers_mut()
        .add_text_header("X-Custom", "kept")
        .expect("header");

    let payload = payload(&email, &envelope);

    assert_eq!(
        &array(r#"{"X-Custom":"kept"}"#),
        at(&payload, "custom_headers")
    );
}

#[test]
fn testEnvelopeSenderAndRecipients() {
    let (mut email, _) = from_to();
    email
        .cc(["cc@example.com"])
        .expect("cc")
        .bcc(["bcc@example.com"])
        .expect("bcc");
    let envelope = envelope(
        "envelopefrom@example.com",
        &[
            "envelopeto@example.com",
            "cc@example.com",
            "bcc@example.com",
        ],
    );

    let payload = Value::Array(payload(&email, &envelope));

    for (key, expected) in [
        ("from", "envelopefrom@example.com"),
        ("to", "envelopeto@example.com"),
        ("cc", "cc@example.com"),
        ("bcc", "bcc@example.com"),
    ] {
        assert!(string_of(path(&payload, key)).contains(expected), "{key}");
    }
}
