//! Port of Symfony\Component\Mailer\Bridge\ZohoCpaas\Tests\Transport\ZohoCpaasSmtpTransportTest.php.
//!
//! Upstream: symfony/zoho-cpaas-mailer Tests/Transport/ZohoCpaasSmtpTransportTest.php

use php2rs_rustfony_zoho_cpaas_mailer::transport::{Server, ZohoCpaasSmtpTransport};
use rstest::rstest;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::test::api::{NativeTracking, native_line};
use symfony_mime::Email;

/// `new ZohoCpaasSmtpTransport('emailapikey', 'PASSWORD', $host, $port, $tls)`.
fn transport(host: Option<&str>, port: Option<i64>, tls: Option<bool>) -> ZohoCpaasSmtpTransport {
    ZohoCpaasSmtpTransport::new(
        "emailapikey",
        "PASSWORD",
        Server { host, port, tls },
        None,
        None,
    )
}

#[rstest]
#[case::default(transport(None, None, None), "smtp://smtp.zeptomail.com:587")]
#[case::tls(transport(None, None, Some(true)), "smtps://smtp.zeptomail.com")]
#[case::host(
    transport(Some("smtp.zeptomail.eu"), None, None),
    "smtp://smtp.zeptomail.eu:587"
)]
#[case::host_tls(
    transport(Some("smtp.zeptomail.eu"), None, Some(true)),
    "smtps://smtp.zeptomail.eu"
)]
#[case::a_port_of_your_own(
    transport(Some("smtp.zeptomail.eu"), Some(2525), None),
    "smtp://smtp.zeptomail.eu:2525"
)]
#[case::a_port_of_your_own_tls_from_the_start(
    transport(None, Some(2465), Some(true)),
    "smtps://smtp.zeptomail.com:2465"
)]
#[case::port_465_alone_is_tls_from_the_start(
    transport(None, Some(465), None),
    "smtps://smtp.zeptomail.com"
)]
fn testToString(#[case] transport: ZohoCpaasSmtpTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

const TRACKING: NativeTracking = NativeTracking {
    opens: "X-TM-OPEN-TRACK",
    clicks: "X-TM-CLICK-TRACK",
    opens_texts: ["true", "false"],
    clicks_texts: ["true", "false"],
};

fn add_tracking_headers(email: &mut Email) {
    ZohoCpaasSmtpTransport::add_tracking_headers(email.get_headers_mut()).expect("headers");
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
fn testExplicitZohoTrackingHeaderWinsOverTrackingHeader() {
    TRACKING.assert_native_wins(true, add_tracking_headers);
}

#[test]
fn testPlainTextTrackingHeaderIsResolved() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header(TrackingHeader::NAME, "opens=false; clicks=true")
        .expect("header");

    add_tracking_headers(&mut email);

    assert_eq!(
        "X-TM-OPEN-TRACK: false",
        native_line(&email, "X-TM-OPEN-TRACK")
    );
    assert_eq!(
        "X-TM-CLICK-TRACK: true",
        native_line(&email, "X-TM-CLICK-TRACK")
    );
    assert!(!email.get_headers().has(TrackingHeader::NAME));
}
