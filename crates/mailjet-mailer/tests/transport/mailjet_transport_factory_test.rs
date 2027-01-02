//! Port of Symfony\Component\Mailer\Bridge\Mailjet\Tests\Transport\MailjetTransportFactoryTest.php.
//!
//! Upstream: symfony/mailjet-mailer Tests/Transport/MailjetTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_mailjet_mailer::transport::{
    MailjetApiTransport, MailjetSmtpTransport, MailjetTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct MailjetTransportFactoryTest;

impl AbstractTransportFactoryTestCase for MailjetTransportFactoryTest {
    /// `new MailjetTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(MailjetTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

/// The transports `createProvider()` expects: the API transport's host and port, or
/// the SMTP transport.
enum Expected {
    Api(Option<&'static str>, Option<i64>),
    Smtp,
}

#[rstest]
#[case::api(dsn("mailjet+api", "default", None, None, None, &[]), true)]
#[case::mailjet(dsn("mailjet", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("mailjet+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("mailjet+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("mailjet+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, MailjetTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("mailjet+api", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Api(None, None))]
#[case::api_host(
    dsn("mailjet+api", "example.com", Some(USER), Some(PASSWORD), None, &[]),
    Expected::Api(Some("example.com"), None)
)]
#[case::api_host_port(
    dsn("mailjet+api", "example.com", Some(USER), Some(PASSWORD), Some(8080), &[]),
    Expected::Api(Some("example.com"), Some(8080))
)]
#[case::mailjet(dsn("mailjet", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
#[case::smtp(dsn("mailjet+smtp", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
#[case::smtps(dsn("mailjet+smtps", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = MailjetTransportFactoryTest;
    match expected {
        Expected::Api(host, port) => {
            let transport = test
                .create::<MailjetApiTransport>(&dsn)
                .expect("a transport")
                .expect("a MailjetApiTransport");
            let expected = MailjetApiTransport::new(
                USER,
                PASSWORD,
                Some(mock_client()),
                None,
                Some(Arc::new(NullLogger)),
                false,
            )
            .expect("transport")
            .set_host(host)
            .set_port(port);
            assert_eq!(expected, *transport);
        }
        Expected::Smtp => {
            let transport = test
                .create::<MailjetSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a MailjetSmtpTransport");
            let expected =
                MailjetSmtpTransport::new(USER, PASSWORD, None, Some(Arc::new(NullLogger)));
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("mailjet+foo", "mailjet", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"mailjet+foo\" scheme is not supported; supported schemes for mailer \"mailjet\" are: \"mailjet\", \"mailjet+api\", \"mailjet+smtp\", \"mailjet+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = MailjetTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::smtp(dsn("mailjet+smtp", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        MailjetTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[rstest]
#[case::mailjet("mailjet")]
#[case::smtp("mailjet+smtp")]
#[case::smtps("mailjet+smtps")]
fn testSmtpTransportRequiresTls(#[case] scheme: &str) {
    let transport = MailjetTransportFactoryTest
        .create::<MailjetSmtpTransport>(&dsn(
            scheme,
            "default",
            Some(USER),
            Some(PASSWORD),
            None,
            &[],
        ))
        .expect("a transport")
        .expect("a MailjetSmtpTransport");
    assert!(transport.is_tls_required());

    let transport: Arc<dyn Any + Send + Sync> = MailjetTransportFactoryTest
        .get_factory()
        .create(&dsn(
            "mailjet+smtp",
            "default",
            Some(USER),
            Some(PASSWORD),
            None,
            &[("require_tls", "false")],
        ))
        .expect("a transport");
    let Ok(transport) = transport.downcast::<MailjetSmtpTransport>() else {
        panic!("a MailjetSmtpTransport");
    };
    assert!(!transport.is_tls_required());
}
