//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Tests\Transport\SendgridSmtpTransportTest.php.
//!
//! Upstream: symfony/sendgrid-mailer Tests/Transport/SendgridSmtpTransportTest.php

use php2rs_compatibility_tools::value::{Value, json};
use php2rs_rustfony_sendgrid_mailer::header::SuppressionGroupHeader;
use php2rs_rustfony_sendgrid_mailer::transport::SendgridSmtpTransport;
use rstest::rstest;
use symfony_mailer::header::TrackingHeader;
use symfony_mailer::test::api::{at, count_headers, get, has_key, path, tracked_email};
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

#[rstest]
#[case::default(
    SendgridSmtpTransport::new("KEY", None, None, None),
    "smtps://smtp.sendgrid.net"
)]
#[case::eu(
    SendgridSmtpTransport::new("KEY", None, None, Some("eu")),
    "smtps://smtp.eu.sendgrid.net"
)]
#[case::global(
    SendgridSmtpTransport::new("KEY", None, None, Some("global")),
    "smtps://smtp.sendgrid.net"
)]
fn testToString(#[case] transport: SendgridSmtpTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testSuppressionGroupHeader() {
    let mut email = Email::new(None, None);
    email.subject("Hello!").expect("subject");
    email
        .to([Address::new("kevin@symfony.com", "Kevin").expect("address")])
        .expect("to");
    email
        .from([Address::new("fabpot@symfony.com", "Fabien").expect("address")])
        .expect("from");
    email
        .text(Some(Body::from("Hello There!")), "utf-8")
        .expect("text");
    email
        .get_headers_mut()
        .add(SuppressionGroupHeader::create(1, &[1, 2, 3, 4, 5]).expect("header"))
        .expect("add");

    SendgridSmtpTransport::add_sendgrid_headers(email.get_headers_mut()).expect("headers");

    assert!(!email.get_headers().has("X-Sendgrid-SuppressionGroup"));
    assert!(email.get_headers().has("X-SMTPAPI"));

    let json = email
        .get_headers()
        .get("X-SMTPAPI")
        .expect("the header")
        .get_body_as_string()
        .expect("a body");
    let Ok(Value::Array(payload)) = json::decode_assoc(&json, 512, false) else {
        panic!("a JSON object");
    };

    let asm = at(&payload, "asm");
    assert!(!get(asm, "group_id").is_null());
    let Value::Array(groups) = get(asm, "groups_to_display") else {
        panic!("groups_to_display");
    };
    assert_eq!(5, groups.len());
    assert!(
        json::decode_assoc(b"[1,2,3,4,5]", 512, false)
            .expect("JSON")
            .identical(get(asm, "groups_to_display"))
    );
}

/// `json_decode()` of the `X-SMTPAPI` header that `addSendgridHeaders()`
/// makes.
fn smtp_api(mut email: Email) -> Value {
    SendgridSmtpTransport::add_sendgrid_headers(email.get_headers_mut()).expect("headers");
    assert_eq!(1, count_headers(&email, "X-SMTPAPI"));
    let json = email
        .get_headers()
        .get("X-SMTPAPI")
        .expect("the header")
        .get_body_as_string()
        .expect("a body");
    json::decode_assoc(&json, 512, false).expect("JSON")
}

#[test]
fn testTrackingHeader() {
    for flag in [true, false] {
        let mut email = tracked_email(Some(flag), Some(flag));
        SendgridSmtpTransport::add_sendgrid_headers(email.get_headers_mut()).expect("headers");
        assert!(!email.get_headers().has("X-Track"));

        let payload = smtp_api(email);
        let enable = Value::Int(i64::from(flag));
        assert_eq!(&enable, path(&payload, "filters.opentrack.settings.enable"));
        assert_eq!(
            &enable,
            path(&payload, "filters.clicktrack.settings.enable")
        );
        assert_eq!(
            &Value::Bool(flag),
            path(&payload, "filters.clicktrack.settings.enable_text")
        );
    }
}

#[test]
fn testTrackingHeaderControlsOpensAndClicksIndependently() {
    let payload = smtp_api(tracked_email(None, Some(false)));

    assert!(!has_key(get(&payload, "filters"), "opentrack"));
    assert_eq!(
        &Value::Int(0),
        path(&payload, "filters.clicktrack.settings.enable")
    );
}

#[test]
fn testTrackingHeaderComposesWithSuppressionGroupHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(SuppressionGroupHeader::create(1, &[1, 2]).expect("header"))
        .expect("add")
        .add(TrackingHeader::create(Some(false), None).expect("header"))
        .expect("add");

    let payload = smtp_api(email);

    assert_eq!(&Value::Int(1), path(&payload, "asm.group_id"));
    assert_eq!(
        &Value::Int(0),
        path(&payload, "filters.opentrack.settings.enable")
    );
}

#[test]
fn testExplicitSmtpApiHeaderWinsOverTrackingHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header(
            "X-SMTPAPI",
            r#"{"filters":{"opentrack":{"settings":{"enable":0}}}}"#,
        )
        .expect("add")
        .add(TrackingHeader::create(Some(true), None).expect("header"))
        .expect("add");

    assert_eq!(
        &Value::Int(0),
        path(&smtp_api(email), "filters.opentrack.settings.enable")
    );
}
