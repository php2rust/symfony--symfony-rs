//! Port of Symfony\Component\Mailer\Bridge\MailKite\Tests\Transport\MailKiteSmtpTransportTest.php.
//!
//! Upstream: symfony/mail-kite-mailer Tests/Transport/MailKiteSmtpTransportTest.php

use rstest::rstest;
use symfony_mail_kite_mailer::transport::MailKiteSmtpTransport;

#[rstest]
#[case::starttls(
    MailKiteSmtpTransport::new("KEY", false, None, None),
    "smtp://smtp.mailkite.dev:587"
)]
#[case::tls(
    MailKiteSmtpTransport::new("KEY", true, None, None),
    "smtps://smtp.mailkite.dev"
)]
fn testToString(#[case] transport: MailKiteSmtpTransport, #[case] expected: &str) {
    assert_eq!(expected, transport.to_string());
}

#[test]
fn testCredentials() {
    let transport = MailKiteSmtpTransport::new("KEY", false, None, None);

    assert_eq!("mailkite", transport.get_username());
    assert_eq!("KEY", transport.get_password());
}

#[test]
fn testSubmissionPortIsNotWrappedInImplicitTls() {
    assert!(
        !MailKiteSmtpTransport::new("KEY", false, None, None).with_stream(|stream| stream.is_tls())
    );
    assert!(
        MailKiteSmtpTransport::new("KEY", true, None, None).with_stream(|stream| stream.is_tls())
    );
}
