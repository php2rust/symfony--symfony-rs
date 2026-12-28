//! Port of Symfony\Component\Mailer\Bridge\Sweego\Tests\Transport\SweegoTransportFactoryTest.php.
//!
//! Upstream: symfony/sweego-mailer Tests/Transport/SweegoTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_sweego_mailer::transport::{
    SweegoApiTransport, SweegoSmtpTransport, SweegoTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct SweegoTransportFactoryTest;

impl AbstractTransportFactoryTestCase for SweegoTransportFactoryTest {
    /// `new SweegoTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(SweegoTransportFactory::new(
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
#[case::sweego(dsn("sweego", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("sweego+smtp", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("sweego+smtp", "example.com", None, None, None, &[]), true)]
#[case::api(dsn("sweego+api", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, SweegoTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::sweego(dsn("sweego", "default", Some(USER), Some(PASSWORD), Some(465), &[]), Expected::Smtp)]
#[case::smtp(dsn("sweego+smtp", "default", Some(USER), Some(PASSWORD), Some(465), &[]), Expected::Smtp)]
#[case::smtp_again(dsn("sweego+smtp", "default", Some(USER), Some(PASSWORD), Some(465), &[]), Expected::Smtp)]
#[case::api(dsn("sweego+api", "default", Some(USER), None, None, &[]), Expected::Api)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = SweegoTransportFactoryTest;
    match expected {
        Expected::Api => {
            let transport = test
                .create::<SweegoApiTransport>(&dsn)
                .expect("a transport")
                .expect("a SweegoApiTransport");
            let expected = SweegoApiTransport::new(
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
                .create::<SweegoSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a SweegoSmtpTransport");
            let expected = SweegoSmtpTransport::new(
                "default",
                465,
                USER,
                PASSWORD,
                None,
                Some(Arc::new(NullLogger)),
            );
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("sweego+foo", "default", Some(USER), Some(PASSWORD), Some(465), &[]),
    Some("The \"sweego+foo\" scheme is not supported; supported schemes for mailer \"sweego\" are: \"sweego\", \"sweego+smtp\", \"sweego+api\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = SweegoTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::smtp(dsn("sweego+smtp", "default", Some(USER), None, None, &[]))]
#[case::api(dsn("sweego+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        SweegoTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
