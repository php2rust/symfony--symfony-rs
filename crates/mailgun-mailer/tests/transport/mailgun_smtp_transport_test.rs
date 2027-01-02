//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Tests\Transport\MailgunSmtpTransportTest.php.
//!
//! Upstream: symfony/mailgun-mailer Tests/Transport/MailgunSmtpTransportTest.php

use php2rs_rustfony_mailgun_mailer::transport::{add_mailgun_headers, add_tracking_headers};
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::NativeTracking;
use symfony_mime::Email;
use symfony_mime::header::Header;

/// `$header->toString()`.
fn line(header: &Header) -> String {
    String::from_utf8(header.to_string().expect("a line")).expect("UTF-8")
}

#[test]
fn testTagAndMetadataHeaders() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header")
        .add(TagHeader::create("password-reset").expect("tag"))
        .expect("header")
        .add(MetadataHeader::create("Color", "blue").expect("metadata"))
        .expect("header")
        .add(MetadataHeader::create("Client-ID", "12345").expect("metadata"))
        .expect("header");

    // addMailgunHeaders() of a MailgunSmtpTransport('user', 'password')
    add_mailgun_headers(email.get_headers_mut()).expect("headers");

    let headers = email.get_headers();
    assert_eq!(3, headers.to_array().expect("lines").len());
    assert_eq!("foo: bar", line(headers.get("foo").expect("foo")));
    assert_eq!(
        "X-Mailgun-Tag: password-reset",
        line(headers.get("X-Mailgun-Tag").expect("tag"))
    );
    assert_eq!(
        "X-Mailgun-Variables: {\"Color\":\"blue\",\"Client-ID\":\"12345\"}",
        line(headers.get("X-Mailgun-Variables").expect("variables"))
    );
}

const TRACKING: NativeTracking = NativeTracking {
    opens: "X-Mailgun-Track-Opens",
    clicks: "X-Mailgun-Track-Clicks",
    opens_texts: ["yes", "no"],
    clicks_texts: ["yes", "no"],
};

/// `addTrackingHeaders()`, through `ReflectionMethod`.
fn add_headers(email: &mut Email) {
    add_tracking_headers(email.get_headers_mut()).expect("headers");
}

#[test]
fn testTrackingHeader() {
    TRACKING.assert_both(add_headers);
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    TRACKING.assert_one_off(false, add_headers);
}

#[test]
fn testExplicitMailgunTrackingHeaderWinsOverTrackingHeader() {
    TRACKING.assert_native_wins(true, add_headers);
}
