//! Port of Symfony\Component\Mailer\Bridge\MailPace\Tests\Transport\MailPaceSmtpTransportTest.php.
//!
//! Upstream: symfony/mail-pace-mailer Tests/Transport/MailPaceSmtpTransportTest.php

use php2rs_rustfony_mail_pace_mailer::transport::MailPaceSmtpTransport;
use symfony_mailer::header::TagHeader;
use symfony_mime::Email;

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

    MailPaceSmtpTransport::add_mail_pace_headers(email.get_headers_mut()).expect("headers");

    assert_eq!(1, email.get_headers().to_array().expect("array").len());
    assert_eq!("foo: bar", header_string(&email, "FOO"));
}

#[test]
fn testTagAndMetadataHeaders() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header")
        .add(TagHeader::create("password-reset").expect("tag"))
        .expect("add")
        .add(TagHeader::create("2nd-tag").expect("tag"))
        .expect("add");

    MailPaceSmtpTransport::add_mail_pace_headers(email.get_headers_mut()).expect("headers");

    assert_eq!(2, email.get_headers().to_array().expect("array").len());
    assert_eq!("foo: bar", header_string(&email, "FOO"));
    assert_eq!(
        "X-MailPace-Tags: password-reset, 2nd-tag",
        header_string(&email, "X-MailPace-Tags")
    );
}
