//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Tests\Transport\MandrillSmtpTransportTest.php.
//!
//! Upstream: symfony/mailchimp-mailer Tests/Transport/MandrillSmtpTransportTest.php

use php2rs_rustfony_mailchimp_mailer::transport::{add_mandrill_headers, add_tracking_headers};
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::test::api::{count_headers, native_line, tracked_email};
use symfony_mime::Email;

use super::{assert_mandrill_headers, tagged_email};

#[test]
fn testTagAndMetadataHeaders() {
    let mut email = tagged_email();

    // addMandrillHeaders() of a MandrillSmtpTransport('user', 'password')
    add_mandrill_headers(email.get_headers_mut()).expect("headers");

    assert_mandrill_headers(&email);
}

/// The `X-MC-Track` line of an email with these tracking flags.
fn track_line(opens: Option<bool>, clicks: Option<bool>) -> String {
    let mut email = tracked_email(opens, clicks);
    add_tracking_headers(email.get_headers_mut()).expect("headers");
    assert!(!email.get_headers().has("X-Track"));
    native_line(&email, "X-MC-Track")
}

#[test]
fn testTrackingHeader() {
    assert_eq!(
        "X-MC-Track: opens,clicks",
        track_line(Some(true), Some(true))
    );
    assert_eq!("X-MC-Track: none", track_line(Some(false), Some(false)));
}

#[test]
fn testTrackingHeaderOnlyEnablesExplicitAspects() {
    assert_eq!("X-MC-Track: opens", track_line(Some(true), None));
}

#[test]
fn testExplicitMandrillTrackingHeaderWinsOverTrackingHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("X-MC-Track", "opens,clicks_htmlonly")
        .expect("header")
        .add(TrackingHeader::create(Some(false), Some(false)).expect("tracking"))
        .expect("header");

    add_tracking_headers(email.get_headers_mut()).expect("headers");

    assert_eq!(1, count_headers(&email, "X-MC-Track"));
    assert_eq!(
        "X-MC-Track: opens,clicks_htmlonly",
        native_line(&email, "X-MC-Track")
    );
    assert!(!email.get_headers().has("X-Track"));
}

#[test]
fn testTrackingHeaderWithBothAspectsUnsetKeepsTheAccountDefaults() {
    assert_eq!("", track_line(None, None));
}
