//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Tests\Transport\SendgridSmtpTransportTest.php.
//!
//! Upstream: symfony/sendgrid-mailer Tests/Transport/SendgridSmtpTransportTest.php

use php_value::{Value, json};
use rstest::rstest;
use symfony_mailer::test::api::{at, get};
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};
use symfony_sendgrid_mailer::header::SuppressionGroupHeader;
use symfony_sendgrid_mailer::transport::SendgridSmtpTransport;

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
