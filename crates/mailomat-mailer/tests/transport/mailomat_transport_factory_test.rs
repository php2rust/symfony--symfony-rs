//! Port of Symfony\Component\Mailer\Bridge\Mailomat\Tests\Transport\MailomatTransportFactoryTest.php.
//!
//! Upstream: symfony/mailomat-mailer Tests/Transport/MailomatTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_mailomat_mailer::transport::{
    MailomatApiTransport, MailomatSmtpTransport, MailomatTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct MailomatTransportFactoryTest;

impl AbstractTransportFactoryTestCase for MailomatTransportFactoryTest {
    /// `new MailomatTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(MailomatTransportFactory::new(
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
    Api(Option<&'static str>, Option<i64>),
    Smtp,
}

#[rstest]
#[case::api(dsn("mailomat+api", "default", None, None, None, &[]), true)]
#[case::mailomat(dsn("mailomat", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("mailomat+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("mailomat+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("mailomat+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, MailomatTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("mailomat+api", "default", Some(USER), None, None, &[]), Expected::Api(None, None))]
#[case::api_host_port(
    dsn("mailomat+api", "example.com", Some(USER), Some(""), Some(8080), &[]),
    Expected::Api(Some("example.com"), Some(8080))
)]
#[case::mailomat(dsn("mailomat", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
#[case::smtp(dsn("mailomat+smtp", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
#[case::smtps(dsn("mailomat+smtps", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = MailomatTransportFactoryTest;
    match expected {
        Expected::Api(host, port) => {
            let transport = test
                .create::<MailomatApiTransport>(&dsn)
                .expect("a transport")
                .expect("a MailomatApiTransport");
            let expected = MailomatApiTransport::new(
                USER,
                Some(mock_client()),
                None,
                Some(Arc::new(NullLogger)),
            )
            .expect("transport")
            .set_host(host)
            .set_port(port);
            assert_eq!(expected, *transport);
        }
        Expected::Smtp => {
            let transport = test
                .create::<MailomatSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a MailomatSmtpTransport");
            let expected =
                MailomatSmtpTransport::new(USER, PASSWORD, None, Some(Arc::new(NullLogger)));
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("mailomat+foo", "default", Some(USER), None, None, &[]),
    Some("The \"mailomat+foo\" scheme is not supported; supported schemes for mailer \"mailomat\" are: \"mailomat\", \"mailomat+api\", \"mailomat+smtp\", \"mailomat+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = MailomatTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::api(dsn("mailomat+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        MailomatTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[test]
fn testSmtpTransportRequiresTls() {
    for scheme in ["mailomat", "mailomat+smtp", "mailomat+smtps"] {
        let transport = MailomatTransportFactoryTest
            .create::<MailomatSmtpTransport>(&dsn(
                scheme,
                "default",
                Some(USER),
                Some(PASSWORD),
                None,
                &[],
            ))
            .expect("a transport")
            .expect("a MailomatSmtpTransport");
        assert!(transport.is_tls_required());
    }

    let transport: Arc<dyn Any + Send + Sync> = MailomatTransportFactoryTest
        .get_factory()
        .create(&dsn(
            "mailomat+smtp",
            "default",
            Some(USER),
            Some(PASSWORD),
            None,
            &[("require_tls", "false")],
        ))
        .expect("a transport");
    let Ok(transport) = transport.downcast::<MailomatSmtpTransport>() else {
        panic!("a MailomatSmtpTransport");
    };
    assert!(!transport.is_tls_required());
}
