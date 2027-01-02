//! Port of Symfony\Component\Mailer\Bridge\Infobip\Tests\Transport\InfobipSmtpTransportTest.php.
//!
//! Upstream: symfony/infobip-mailer Tests/Transport/InfobipSmtpTransportTest.php

use php2rs_rustfony_infobip_mailer::transport::InfobipSmtpTransport;
use symfony_mailer::test::api::NativeTracking;
use symfony_mime::Email;

const TRACKING: NativeTracking = NativeTracking {
    opens: "X-Infobip-TrackOpens",
    clicks: "X-Infobip-TrackClicks",
    opens_texts: ["true", "false"],
    clicks_texts: ["true", "false"],
};

/// `addTrackingHeaders()`, through `ReflectionMethod`.
fn add_tracking_headers(email: &mut Email) {
    InfobipSmtpTransport::add_tracking_headers(email.get_headers_mut()).expect("headers");
}

#[test]
fn testTrackingHeader() {
    TRACKING.assert_both(add_tracking_headers);
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    TRACKING.assert_one_off(false, add_tracking_headers);
}

#[test]
fn testExplicitInfobipTrackingHeaderWinsOverTrackingHeader() {
    TRACKING.assert_native_wins(true, add_tracking_headers);
}
