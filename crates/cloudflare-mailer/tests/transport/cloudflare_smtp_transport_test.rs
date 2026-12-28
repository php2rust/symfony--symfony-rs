//! Port of Symfony\Component\Mailer\Bridge\Cloudflare\Tests\Transport\CloudflareSmtpTransportTest.php.
//!
//! Upstream: symfony/cloudflare-mailer Tests/Transport/CloudflareSmtpTransportTest.php

use php2rs_rustfony_cloudflare_mailer::transport::CloudflareSmtpTransport;
use rstest::rstest;

#[rstest]
#[case::default(
    CloudflareSmtpTransport::new("API_TOKEN", None, None),
    "smtps://smtp.mx.cloudflare.net"
)]
fn testToString(#[case] transport: CloudflareSmtpTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCredentials() {
    let transport = CloudflareSmtpTransport::new("API_TOKEN", None, None);

    // Cloudflare requires literal value `api_token` as username.
    assert_eq!("api_token", transport.get_username());
    assert_eq!("API_TOKEN", transport.get_password());
}
