//! Port of Symfony\Component\Mailer\Bridge\TurboSmtp\Tests\Transport\TurboSmtpSmtpTransportTest.php.
//!
//! Upstream: symfony/turbo-smtp-mailer Tests/Transport/TurboSmtpSmtpTransportTest.php

use php2rs_rustfony_turbo_smtp_mailer::transport::TurboSmtpSmtpTransport;
use rstest::rstest;

#[rstest]
#[case::default(
    TurboSmtpSmtpTransport::new("pro.turbo-smtp.com", "KEY", "SECRET", None, None),
    "smtp://pro.turbo-smtp.com:587"
)]
#[case::eu(
    TurboSmtpSmtpTransport::new("pro.eu.turbo-smtp.com", "KEY", "SECRET", None, None),
    "smtp://pro.eu.turbo-smtp.com:587"
)]
fn testToString(#[case] transport: TurboSmtpSmtpTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCredentials() {
    let transport = TurboSmtpSmtpTransport::new("pro.turbo-smtp.com", "KEY", "SECRET", None, None);

    assert_eq!("KEY", transport.get_username());
    assert_eq!("SECRET", transport.get_password());
}

#[test]
fn testSubmissionPortIsNotWrappedInImplicitTls() {
    assert!(
        !TurboSmtpSmtpTransport::new("pro.turbo-smtp.com", "KEY", "SECRET", None, None)
            .with_stream(|stream| stream.is_tls())
    );
}
