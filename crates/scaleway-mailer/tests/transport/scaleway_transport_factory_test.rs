//! Port of Symfony\Component\Mailer\Bridge\Scaleway\Tests\Transport\ScalewayTransportFactoryTest.php.
//!
//! Upstream: symfony/scaleway-mailer Tests/Transport/ScalewayTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_scaleway_mailer::transport::{
    ScalewayApiTransport, ScalewaySmtpTransport, ScalewayTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct ScalewayTransportFactoryTest;

impl AbstractTransportFactoryTestCase for ScalewayTransportFactoryTest {
    /// `new ScalewayTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(ScalewayTransportFactory::new(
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
    Api(Option<&'static str>),
    Smtp,
}

#[rstest]
#[case::api(dsn("scaleway+api", "default", None, None, None, &[]), true)]
#[case::scaleway(dsn("scaleway", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("scaleway+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("scaleway+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("scaleway+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, ScalewayTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api_region(
    dsn("scaleway+api", "default", Some(USER), Some(PASSWORD), None, &[("region", "fr-par")]),
    Expected::Api(Some("fr-par"))
)]
#[case::api(dsn("scaleway", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Api(None))]
#[case::smtp(dsn("scaleway+smtp", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
#[case::smtps(dsn("scaleway+smtps", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = ScalewayTransportFactoryTest;
    match expected {
        Expected::Api(region) => {
            let transport = test
                .create::<ScalewayApiTransport>(&dsn)
                .expect("a transport")
                .expect("a ScalewayApiTransport");
            let expected = ScalewayApiTransport::new(
                USER,
                PASSWORD,
                region.map(str::to_owned),
                Some(mock_client()),
                None,
                Some(Arc::new(NullLogger)),
            )
            .expect("transport");
            assert_eq!(expected, *transport);
        }
        Expected::Smtp => {
            let transport = test
                .create::<ScalewaySmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a ScalewaySmtpTransport");
            let expected =
                ScalewaySmtpTransport::new(USER, PASSWORD, None, Some(Arc::new(NullLogger)));
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("scaleway+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"scaleway+foo\" scheme is not supported; supported schemes for mailer \"scaleway\" are: \"scaleway\", \"scaleway+api\", \"scaleway+smtp\", \"scaleway+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = ScalewayTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::no_password(dsn("scaleway+api", "default", Some(USER), None, None, &[]))]
#[case::no_user(dsn("scaleway+api", "default", None, Some(PASSWORD), None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        ScalewayTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
