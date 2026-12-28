//! Port of Symfony\Component\Mailer\Bridge\Cloudflare\Tests\Transport\CloudflareApiTransportTest.php.
//!
//! Upstream: symfony/cloudflare-mailer Tests/Transport/CloudflareApiTransportTest.php

use php2rs_rustfony_cloudflare_mailer::transport::CloudflareApiTransport;
use rstest::rstest;
use symfony_mailer::header::MetadataHeader;
use symfony_mailer::test::api::{Exchange, envelope, exchange, has_key, mail, path, string_of};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mime::part::{Body, DataPart};
use symfony_mime::{Address, Email};

fn transport(client: Option<SharedHttpClient>) -> CloudflareApiTransport {
    CloudflareApiTransport::new("ACCOUNT_ID", "API_TOKEN", client, None, None).expect("transport")
}

fn send(email: Email) -> Exchange {
    let sent = exchange(|client| transport(Some(client)), email, None, ("{}", 200));
    assert!(sent.sent.is_ok());
    sent
}

fn text(email: &mut Email) {
    email
        .text(Some(Body::from("Test text")), "utf-8")
        .expect("text");
}

fn address(address: &str, name: &str) -> Address {
    Address::new(address, name).expect("address")
}

#[track_caller]
fn assert_strings(sent: &Exchange, expected: &[(&str, &str)]) {
    for (key, value) in expected {
        assert_eq!(*value, string_of(path(&sent.body, key)), "{key}");
    }
}

#[rstest]
#[case::default(transport(None), "cloudflare+api://api.cloudflare.com")]
#[case::host(
    transport(None).set_host(Some("example.com")),
    "cloudflare+api://example.com"
)]
fn testToString(#[case] transport: CloudflareApiTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSend() {
    let mut email = Email::new(None, None);
    email
        .from([address("from@example.com", "Sender")])
        .expect("from")
        .subject("Test subject")
        .expect("subject")
        .to(["to@example.com"])
        .expect("to")
        .attach("foo", Some(b"example.txt"), Some("text/plain"))
        .expect("attach")
        .bcc(["bcc@example.com"])
        .expect("bcc")
        .cc(["cc@example.com"])
        .expect("cc")
        .html(Some(Body::from("<p>Test html</p>")), "utf-8")
        .expect("html")
        .reply_to(["reply@example.com"])
        .expect("reply-to");
    text(&mut email);
    email
        .get_headers_mut()
        .add(MetadataHeader::create("Custom-Header", "value").expect("metadata"))
        .expect("header");

    let sent = send(email);

    assert_eq!("POST", sent.method);
    assert_eq!(
        "https://api.cloudflare.com/client/v4/accounts/ACCOUNT_ID/email/sending/send",
        sent.url
    );
    assert!(
        sent.headers()
            .contains(&"Authorization: Bearer API_TOKEN".to_owned())
    );
    assert_strings(
        &sent,
        &[
            ("from.address", "from@example.com"),
            ("from.name", "Sender"),
            ("subject", "Test subject"),
            ("to.0.address", "to@example.com"),
            ("attachments.0.content", "Zm9v"),
            ("attachments.0.disposition", "attachment"),
            ("attachments.0.filename", "example.txt"),
            ("attachments.0.type", "text/plain"),
            ("bcc.0.address", "bcc@example.com"),
            ("cc.0.address", "cc@example.com"),
            ("headers.X-Metadata-Custom-Header", "value"),
            ("html", "<p>Test html</p>"),
            ("reply_to.address", "reply@example.com"),
            ("text", "Test text"),
        ],
    );
}

#[test]
fn testSendUsesTheEnvelopeRecipients() {
    let mut email = mail("from@example.com", &["to@example.com"]);
    email
        .cc(["cc@example.com"])
        .expect("cc")
        .bcc(["bcc@example.com"])
        .expect("bcc");
    text(&mut email);
    let envelope = envelope("sender@example.com", &["redirected@example.com"]);

    let sent = exchange(
        |client| transport(Some(client)),
        email,
        Some(&envelope),
        ("{}", 200),
    );

    assert!(sent.sent.is_ok());
    assert_strings(
        &sent,
        &[
            ("from.address", "sender@example.com"),
            ("to.0.address", "redirected@example.com"),
        ],
    );
}

#[test]
fn testSendWithMultipleRecipientsAndReplyTo() {
    let mut email = mail(
        "from@example.com",
        &["first@example.com", "second@example.com"],
    );
    email
        .cc(["cc1@example.com", "cc2@example.com"])
        .expect("cc")
        .bcc(["bcc1@example.com", "bcc2@example.com"])
        .expect("bcc")
        .reply_to(["reply1@example.com", "reply2@example.com"])
        .expect("reply-to");
    text(&mut email);

    assert_strings(
        &send(email),
        &[
            ("to.0.address", "first@example.com"),
            ("to.1.address", "second@example.com"),
            ("cc.0.address", "cc1@example.com"),
            ("cc.1.address", "cc2@example.com"),
            ("bcc.0.address", "bcc1@example.com"),
            ("bcc.1.address", "bcc2@example.com"),
            ("reply_to.address", "reply1@example.com"),
        ],
    );
}

/// The email of the two tests on names, sent.
fn send_with_names(names: [&str; 5]) -> Exchange {
    let [from, to, cc, bcc, reply_to] = names;
    let mut email = Email::new(None, None);
    email
        .from([address("from@example.com", from)])
        .expect("from")
        .to([address("to@example.com", to)])
        .expect("to")
        .cc([address("cc@example.com", cc)])
        .expect("cc")
        .bcc([address("bcc@example.com", bcc)])
        .expect("bcc")
        .reply_to([address("reply@example.com", reply_to)])
        .expect("reply-to");
    text(&mut email);
    let sent = send(email);
    assert_strings(
        &sent,
        &[
            ("from.address", "from@example.com"),
            ("to.0.address", "to@example.com"),
            ("cc.0.address", "cc@example.com"),
            ("bcc.0.address", "bcc@example.com"),
            ("reply_to.address", "reply@example.com"),
        ],
    );
    sent
}

const NAME_KEYS: [&str; 5] = [
    "from.name",
    "to.0.name",
    "cc.0.name",
    "bcc.0.name",
    "reply_to.name",
];

#[test]
fn testSendWithUnnamedAddresses() {
    let sent = send_with_names([""; 5]);

    for key in NAME_KEYS {
        assert_eq!(
            &php2rs_compatibility_tools::value::Value::from(""),
            path(&sent.body, key),
            "{key}"
        );
    }
}

#[test]
fn testSendWithNamedAddresses() {
    let names = ["From", "To", "Cc", "Bcc", "Reply"];
    let sent = send_with_names(names);

    for (key, name) in NAME_KEYS.into_iter().zip(names) {
        assert_eq!(name, string_of(path(&sent.body, key)));
    }
}

#[test]
fn testSendWithInlineAttachment() {
    let mut email = mail("from@example.com", &["to@example.com"]);
    text(&mut email);
    let mut part = DataPart::new("logo", Some(b"logo.png"), Some("image/png"), None).expect("part");
    part.as_inline();
    email.add_part(part);

    let sent = send(email);

    assert_strings(
        &sent,
        &[
            ("attachments.0.disposition", "inline"),
            ("attachments.0.filename", "logo.png"),
            ("attachments.0.type", "image/png"),
        ],
    );
    assert!(has_key(path(&sent.body, "attachments.0"), "content_id"));
}

#[test]
fn testSendUsesTheConfiguredHostAndPort() {
    let mut email = mail("from@example.com", &["to@example.com"]);
    text(&mut email);

    let sent = exchange(
        |client| {
            transport(Some(client))
                .set_host(Some("example.com"))
                .set_port(Some(8443))
        },
        email,
        None,
        ("{}", 200),
    );

    assert_eq!(
        "https://example.com:8443/client/v4/accounts/ACCOUNT_ID/email/sending/send",
        sent.url
    );
}

/// `testErrorResponse` and `testMalformedResponse` (which only ask for an
/// `HttpTransportException`), with the message.
#[track_caller]
fn assert_refused(response: (&str, i64), message: &str) {
    let mut email = mail("from@example.com", &["to@example.com"]);
    text(&mut email);

    let sent = exchange(|client| transport(Some(client)), email, None, response);

    let error = sent.sent.expect_err("an HttpTransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\HttpTransportException"));
    assert_eq!(message, error.message());
}

#[test]
fn testErrorResponse() {
    assert_refused(
        (
            r#"{"errors":[{"code":10004,"message":"email.sending.error.throttled"}]}"#,
            429,
        ),
        "Unable to send an email: email.sending.error.throttled (code: 429)",
    );
}

#[test]
fn testMalformedResponse() {
    assert_refused(
        ("Internal server error", 500),
        "Unable to send an email: Internal server error (code: 500)",
    );
}
