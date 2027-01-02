//! Port of Symfony\Component\Mailer\Bridge\Postmark\Tests\Transport\PostmarkSmtpTransportTest.php.
//!
//! Upstream: symfony/postmark-mailer Tests/Transport/PostmarkSmtpTransportTest.php

use php2rs_rustfony_postmark_mailer::transport::{MessageStreamHeader, PostmarkSmtpTransport};
use symfony_mailer::header::{MetadataHeader, TagHeader};
use symfony_mailer::test::api::{NativeTracking, native_line};
use symfony_mime::Email;
use symfony_mime::header::Headers;

/// `$email->getHeaders()->get($name)->toString()`.
fn header_line(headers: &Headers, name: &str) -> String {
    String::from_utf8(
        headers
            .get(name)
            .expect("the header")
            .to_string()
            .expect("a line"),
    )
    .expect("UTF-8")
}

/// `addPostmarkHeaders()` of an `ACCESS_KEY` transport, through
/// `ReflectionMethod`.
fn add_postmark_headers(email: &mut Email) -> symfony_mailer::exception::Result<()> {
    PostmarkSmtpTransport::new("ACCESS_KEY", None, None)
        .add_postmark_headers(email.get_headers_mut())
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    add_postmark_headers(&mut email).expect("headers");

    let headers = email.get_headers();
    assert_eq!(2, headers.to_array().expect("lines").len());
    assert_eq!("X-PM-KeepID: true", header_line(headers, "X-PM-KeepID"));
    assert_eq!("foo: bar", header_line(headers, "FOO"));
}

#[test]
fn testTagAndMetadataAndMessageStreamHeaders() {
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
        .expect("header")
        .add(MessageStreamHeader::create("broadcasts").expect("stream"))
        .expect("header");

    add_postmark_headers(&mut email).expect("headers");

    let headers = email.get_headers();
    assert_eq!(6, headers.to_array().expect("lines").len());
    assert_eq!("foo: bar", header_line(headers, "FOO"));
    assert_eq!("X-PM-KeepID: true", header_line(headers, "X-PM-KeepID"));
    assert_eq!("X-PM-Tag: password-reset", header_line(headers, "X-PM-Tag"));
    assert_eq!(
        "X-PM-Metadata-Color: blue",
        header_line(headers, "X-PM-Metadata-Color")
    );
    assert_eq!(
        "X-PM-Metadata-Client-ID: 12345",
        header_line(headers, "X-PM-Metadata-Client-ID")
    );
    assert_eq!(
        "X-PM-Message-Stream: broadcasts",
        header_line(headers, "X-PM-Message-Stream")
    );
}

#[test]
fn testMultipleTagsAreNotAllowed() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(TagHeader::create("tag1").expect("tag"))
        .expect("header")
        .add(TagHeader::create("tag2").expect("tag"))
        .expect("header");

    let error = add_postmark_headers(&mut email).expect_err("a TransportException");

    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
}

const TRACKING: NativeTracking = NativeTracking {
    opens: "X-PM-TrackOpens",
    clicks: "X-PM-TrackLinks",
    opens_texts: ["true", "false"],
    clicks_texts: ["HtmlAndText", "None"],
};

/// `addTrackingHeaders()`, through `ReflectionMethod`.
fn add_headers(email: &mut Email) {
    PostmarkSmtpTransport::add_tracking_headers(email.get_headers_mut()).expect("headers");
}

#[test]
fn testTrackingHeader() {
    TRACKING.assert_both(add_headers);
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    TRACKING.assert_one_off(true, add_headers);
}

#[test]
fn testExplicitPostmarkTrackingHeaderWinsOverTrackingHeader() {
    TRACKING.assert_native_wins(true, add_headers);
}

#[test]
fn testPlainTextTrackingHeaderIsResolved() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("X-Track", "opens=false; clicks=false")
        .expect("header");

    add_headers(&mut email);

    assert_eq!(
        "X-PM-TrackOpens: false",
        native_line(&email, "X-PM-TrackOpens")
    );
    assert_eq!(
        "X-PM-TrackLinks: None",
        native_line(&email, "X-PM-TrackLinks")
    );
    assert!(!email.get_headers().has("X-Track"));
}
