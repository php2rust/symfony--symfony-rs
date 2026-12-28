//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Tests\Transport\MailerSendTransportFactoryTest.php.
//!
//! Upstream: symfony/mailer-send-mailer Tests/Transport/MailerSendTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_mailer_send_mailer::transport::{
    MailerSendApiTransport, MailerSendSmtpTransport, MailerSendTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct MailerSendTransportFactoryTest;

impl AbstractTransportFactoryTestCase for MailerSendTransportFactoryTest {
    /// `new MailerSendTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(MailerSendTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

/// The transports `createProvider()` expects.
enum Expected {
    Api,
    Smtp,
}

#[rstest]
#[case::mailersend(dsn("mailersend", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("mailersend+smtp", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("mailersend+smtp", "example.com", None, None, None, &[]), true)]
#[case::api(dsn("mailersend+api", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, MailerSendTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::mailersend(dsn("mailersend", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
#[case::smtp(dsn("mailersend+smtp", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
#[case::smtp_port(dsn("mailersend+smtp", "default", Some(USER), Some(PASSWORD), Some(465), &[]), Expected::Smtp)]
#[case::api(dsn("mailersend+api", "default", Some(USER), None, None, &[]), Expected::Api)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = MailerSendTransportFactoryTest;
    match expected {
        Expected::Api => {
            let transport = test
                .create::<MailerSendApiTransport>(&dsn)
                .expect("a transport")
                .expect("a MailerSendApiTransport");
            let expected = MailerSendApiTransport::new(
                USER,
                Some(mock_client()),
                None,
                Some(Arc::new(NullLogger)),
            )
            .expect("transport");
            assert_eq!(expected, *transport);
        }
        Expected::Smtp => {
            let transport = test
                .create::<MailerSendSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a MailerSendSmtpTransport");
            let expected =
                MailerSendSmtpTransport::new(USER, PASSWORD, None, Some(Arc::new(NullLogger)));
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("mailersend+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"mailersend+foo\" scheme is not supported; supported schemes for mailer \"mailersend\" are: \"mailersend\", \"mailersend+smtp\", \"mailersend+api\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = MailerSendTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::smtp_without_password(dsn("mailersend+smtp", "default", Some(USER), None, None, &[]))]
#[case::smtp_without_user(dsn("mailersend+smtp", "default", None, Some(PASSWORD), None, &[]))]
#[case::api_without_user(dsn("mailersend+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        MailerSendTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[rstest]
#[case::mailersend("mailersend")]
#[case::smtp("mailersend+smtp")]
fn testSmtpTransportRequiresTls(#[case] scheme: &str) {
    let transport = MailerSendTransportFactoryTest
        .create::<MailerSendSmtpTransport>(&dsn(
            scheme,
            "default",
            Some(USER),
            Some(PASSWORD),
            None,
            &[],
        ))
        .expect("a transport")
        .expect("a MailerSendSmtpTransport");
    assert!(transport.is_tls_required());

    let transport: Arc<dyn Any + Send + Sync> = MailerSendTransportFactoryTest
        .get_factory()
        .create(&dsn(
            "mailersend+smtp",
            "default",
            Some(USER),
            Some(PASSWORD),
            None,
            &[("require_tls", "false")],
        ))
        .expect("a transport");
    let Ok(transport) = transport.downcast::<MailerSendSmtpTransport>() else {
        panic!("a MailerSendSmtpTransport");
    };
    assert!(!transport.is_tls_required());
}
