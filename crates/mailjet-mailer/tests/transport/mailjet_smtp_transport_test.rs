//! Port of Symfony\Component\Mailer\Bridge\Mailjet\Tests\Transport\MailjetSmtpTransportTest.php.
//!
//! Upstream: symfony/mailjet-mailer Tests/Transport/MailjetSmtpTransportTest.php

use php2rs_rustfony_mailjet_mailer::transport::MailjetSmtpTransport;
use symfony_mailer::test::api::NativeTracking;
use symfony_mime::Email;

const TRACKING: NativeTracking = NativeTracking {
    opens: "X-Mailjet-TrackOpen",
    clicks: "X-Mailjet-TrackClick",
    opens_texts: ["1", "0"],
    clicks_texts: ["1", "0"],
};

/// `addTrackingHeaders()`, through `ReflectionMethod`.
fn add_tracking_headers(email: &mut Email) {
    MailjetSmtpTransport::add_tracking_headers(email.get_headers_mut()).expect("headers");
}

#[test]
fn testTrackingHeader() {
    TRACKING.assert_both(add_tracking_headers);
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    TRACKING.assert_one_off(true, add_tracking_headers);
}

#[test]
fn testExplicitMailjetTrackingHeaderWinsOverTrackingHeader() {
    TRACKING.assert_native_wins(false, add_tracking_headers);
}
