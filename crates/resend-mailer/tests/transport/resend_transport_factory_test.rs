//! Port of Symfony\Component\Mailer\Bridge\Resend\Tests\Transport\ResendTransportFactoryTest.php.
//!
//! Upstream: symfony/resend-mailer Tests/Transport/ResendTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_resend_mailer::transport::{
    ResendApiTransport, ResendSmtpTransport, ResendTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct ResendTransportFactoryTest;

impl AbstractTransportFactoryTestCase for ResendTransportFactoryTest {
    /// `new ResendTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(ResendTransportFactory::new(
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
#[case::resend(dsn("resend", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("resend+smtp", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("resend+smtp", "example.com", None, None, None, &[]), true)]
#[case::api(dsn("resend+api", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, ResendTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::resend(dsn("resend", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
#[case::smtp(dsn("resend+smtp", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
#[case::smtp_port(dsn("resend+smtp", "default", Some(USER), Some(PASSWORD), Some(465), &[]), Expected::Smtp)]
#[case::api(dsn("resend+api", "default", Some(USER), None, None, &[]), Expected::Api)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = ResendTransportFactoryTest;
    match expected {
        Expected::Api => {
            let transport = test
                .create::<ResendApiTransport>(&dsn)
                .expect("a transport")
                .expect("a ResendApiTransport");
            let expected = ResendApiTransport::new(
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
                .create::<ResendSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a ResendSmtpTransport");
            let expected = ResendSmtpTransport::new(PASSWORD, None, Some(Arc::new(NullLogger)));
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("resend+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"resend+foo\" scheme is not supported; supported schemes for mailer \"resend\" are: \"resend\", \"resend+smtp\", \"resend+api\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = ResendTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::smtp(dsn("resend+smtp", "default", Some(USER), None, None, &[]))]
#[case::api(dsn("resend+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        ResendTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
