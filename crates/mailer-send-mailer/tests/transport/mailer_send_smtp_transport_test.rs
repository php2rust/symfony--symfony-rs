//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Tests\Transport\MailerSendSmtpTransportTest.php.
//!
//! Upstream: symfony/mailer-send-mailer Tests/Transport/MailerSendSmtpTransportTest.php

use php2rs_rustfony_mailer_send_mailer::transport::MailerSendSmtpTransport;
use symfony_mailer::exception::Result;
use symfony_mailer::test::api::native_line;
use symfony_mime::Email;

use super::{TOO_MANY_TAGS, tagged_email};

/// `addMailerSendHeaders()`, through `ReflectionMethod`.
fn add_mailer_send_headers(email: &mut Email) -> Result<()> {
    MailerSendSmtpTransport::add_mailer_send_headers(email.get_headers_mut())
}

#[test]
fn testTagHeaders() {
    let mut email = tagged_email(&["tag1", "tag2"]);

    add_mailer_send_headers(&mut email).expect("headers");

    assert_eq!(
        "X-MailerSend-Tags: tag1,tag2",
        native_line(&email, "X-MailerSend-Tags")
    );
    assert!(!email.get_headers().has("X-Tag"));
}

#[test]
fn testCustomHeaderIsKept() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    add_mailer_send_headers(&mut email).expect("headers");

    assert_eq!(1, email.get_headers().to_array().expect("lines").len());
    assert_eq!("foo: bar", native_line(&email, "FOO"));
}

#[test]
fn testTagHeadersThrowsForTooManyTags() {
    let mut email = tagged_email(&["tag0", "tag1", "tag2", "tag3", "tag4", "tag5"]);

    let error = add_mailer_send_headers(&mut email).expect_err("a TransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!(TOO_MANY_TAGS, error.message());
}
