//! Port of Symfony\Component\Mailer\Bridge\Mailtrap\Tests\Transport\MailtrapSmtpTransportTest.php.
//!
//! Upstream: symfony/mailtrap-mailer Tests/Transport/MailtrapSmtpTransportTest.php

use php2rs_rustfony_mailtrap_mailer::transport::MailtrapSmtpTransport;
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mime::Email;

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Mailer\\Exception\\TransportException";

fn header_string(email: &Email, name: &str) -> String {
    String::from_utf8_lossy(
        &email
            .get_headers()
            .get(name)
            .expect("the header")
            .to_string()
            .expect("string"),
    )
    .into_owned()
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    MailtrapSmtpTransport::add_mailtrap_headers(email.get_headers_mut()).expect("headers");

    assert_eq!(1, email.get_headers().to_array().expect("array").len());
    assert_eq!("foo: bar", header_string(&email, "FOO"));
}

#[test]
fn testTagAndMetadata() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header")
        .add(TagHeader::create("password-reset").expect("tag"))
        .expect("add")
        .add(MetadataHeader::create("Color", "blue").expect("metadata"))
        .expect("add")
        .add(MetadataHeader::create("Client-ID", "12345").expect("metadata"))
        .expect("add");

    MailtrapSmtpTransport::add_mailtrap_headers(email.get_headers_mut()).expect("headers");

    assert_eq!(3, email.get_headers().to_array().expect("array").len());
    assert_eq!("foo: bar", header_string(&email, "FOO"));
    assert_eq!(
        "X-MT-Category: password-reset",
        header_string(&email, "X-MT-Category")
    );
    assert_eq!(
        r#"X-MT-Custom-Variables: {"Color":"blue","Client-ID":"12345"}"#,
        header_string(&email, "X-MT-Custom-Variables")
    );
}

#[test]
fn testMultipleTagsAreNotAllowed() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(TagHeader::create("tag1").expect("tag"))
        .expect("add")
        .add(TagHeader::create("tag2").expect("tag"))
        .expect("add");

    let error = MailtrapSmtpTransport::add_mailtrap_headers(email.get_headers_mut())
        .expect_err("a TransportException");

    assert!(error.is_a(TRANSPORT_EXCEPTION));
}
