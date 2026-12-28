//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Tests\Transport\MailgunTransportFactoryTest.php.
//!
//! Upstream: symfony/mailgun-mailer Tests/Transport/MailgunTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_mailgun_mailer::transport::{
    MailgunApiTransport, MailgunHttpTransport, MailgunSmtpTransport, MailgunTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct MailgunTransportFactoryTest;

impl AbstractTransportFactoryTestCase for MailgunTransportFactoryTest {
    /// `new MailgunTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(MailgunTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

/// The transports `createProvider()` expects: the region, host and port.
enum Expected {
    Api(Option<&'static str>, Option<&'static str>, Option<i64>),
    Http(Option<&'static str>, Option<i64>),
    Smtp,
}

#[rstest]
#[case::api(dsn("mailgun+api", "default", None, None, None, &[]), true)]
#[case::mailgun(dsn("mailgun", "default", None, None, None, &[]), true)]
#[case::https(dsn("mailgun+https", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("mailgun+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("mailgun+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("mailgun+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, MailgunTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("mailgun+api", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Api(None, None, None))]
#[case::api_region(
    dsn("mailgun+api", "default", Some(USER), Some(PASSWORD), None, &[("region", "eu")]),
    Expected::Api(Some("eu"), None, None)
)]
#[case::api_host_port(
    dsn("mailgun+api", "example.com", Some(USER), Some(PASSWORD), Some(8080), &[]),
    Expected::Api(None, Some("example.com"), Some(8080))
)]
#[case::mailgun(dsn("mailgun", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Http(None, None))]
#[case::https(dsn("mailgun+https", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Http(None, None))]
#[case::https_host_port(
    dsn("mailgun+https", "example.com", Some(USER), Some(PASSWORD), Some(8080), &[]),
    Expected::Http(Some("example.com"), Some(8080))
)]
#[case::smtp(dsn("mailgun+smtp", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
#[case::smtps(dsn("mailgun+smtps", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = MailgunTransportFactoryTest;
    let logger = || Some(Arc::new(NullLogger) as Arc<dyn psr_log::LoggerInterface>);
    match expected {
        Expected::Api(region, host, port) => {
            let transport = test
                .create::<MailgunApiTransport>(&dsn)
                .expect("a transport")
                .expect("a MailgunApiTransport");
            let expected = MailgunApiTransport::new(
                USER,
                PASSWORD,
                region,
                Some(mock_client()),
                None,
                logger(),
            )
            .expect("transport")
            .set_host(host)
            .set_port(port);
            assert_eq!(expected, *transport);
        }
        Expected::Http(host, port) => {
            let transport = test
                .create::<MailgunHttpTransport>(&dsn)
                .expect("a transport")
                .expect("a MailgunHttpTransport");
            let expected = MailgunHttpTransport::new(
                USER,
                PASSWORD,
                None,
                Some(mock_client()),
                None,
                logger(),
            )
            .expect("transport")
            .set_host(host)
            .set_port(port);
            assert_eq!(expected, *transport);
        }
        Expected::Smtp => {
            let transport = test
                .create::<MailgunSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a MailgunSmtpTransport");
            let expected = MailgunSmtpTransport::new(USER, PASSWORD, None, None, logger());
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("mailgun+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"mailgun+foo\" scheme is not supported; supported schemes for mailer \"mailgun\" are: \"mailgun\", \"mailgun+api\", \"mailgun+https\", \"mailgun+smtp\", \"mailgun+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = MailgunTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::without_password(dsn("mailgun+api", "default", Some(USER), None, None, &[]))]
#[case::without_user(dsn("mailgun+api", "default", None, Some(PASSWORD), None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        MailgunTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[rstest]
#[case::smtp("mailgun+smtp")]
#[case::smtps("mailgun+smtps")]
fn testSmtpTransportRequiresTls(#[case] scheme: &str) {
    let transport = MailgunTransportFactoryTest
        .create::<MailgunSmtpTransport>(&dsn(
            scheme,
            "default",
            Some(USER),
            Some(PASSWORD),
            None,
            &[],
        ))
        .expect("a transport")
        .expect("a MailgunSmtpTransport");
    assert!(transport.is_tls_required());

    let transport: Arc<dyn Any + Send + Sync> = MailgunTransportFactoryTest
        .get_factory()
        .create(&dsn(
            "mailgun+smtp",
            "default",
            Some(USER),
            Some(PASSWORD),
            None,
            &[("require_tls", "false")],
        ))
        .expect("a transport");
    let Ok(transport) = transport.downcast::<MailgunSmtpTransport>() else {
        panic!("a MailgunSmtpTransport");
    };
    assert!(!transport.is_tls_required());
}
