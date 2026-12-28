//! Port of Symfony\Component\Mailer\Bridge\PufferPost\Tests\Transport\PufferPostTransportFactoryTest.php.
//!
//! Upstream: symfony/puffer-post-mailer Tests/Transport/PufferPostTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_puffer_post_mailer::transport::{
    PufferPostApiTransport, PufferPostTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, USER, dsn};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct PufferPostTransportFactoryTest;

impl AbstractTransportFactoryTestCase for PufferPostTransportFactoryTest {
    /// `new PufferPostTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(PufferPostTransportFactory::new(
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
    Api(PufferPostApiTransport),
}

fn api(host: Option<&str>, port: Option<i64>) -> Expected {
    Expected::Api(
        PufferPostApiTransport::new(USER, Some(mock_client()), None, Some(Arc::new(NullLogger)))
            .expect("transport")
            .set_host(host)
            .set_port(port),
    )
}

#[rstest]
#[case::pufferpost(dsn("pufferpost", "default", None, None, None, &[]), true)]
#[case::api(dsn("pufferpost+api", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, PufferPostTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::pufferpost(dsn("pufferpost", "default", Some(USER), None, None, &[]), api(None, None))]
#[case::api(dsn("pufferpost+api", "default", Some(USER), None, None, &[]), api(None, None))]
#[case::api_host(dsn("pufferpost+api", "example.com", Some(USER), None, None, &[]), api(Some("example.com"), None))]
#[case::api_host_port(dsn("pufferpost+api", "example.com", Some(USER), None, Some(8080), &[]), api(Some("example.com"), Some(8080)))]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = PufferPostTransportFactoryTest;
    match expected {
        Expected::Api(expected) => assert_eq!(
            expected,
            *test
                .create::<PufferPostApiTransport>(&dsn)
                .expect("a transport")
                .expect("a PufferPostApiTransport")
        ),
    }
}

#[rstest]
#[case::foo(
    dsn("pufferpost+foo", "default", None, None, None, &[]),
    "The \"pufferpost+foo\" scheme is not supported; supported schemes for mailer \"pufferpost\" are: \"pufferpost\", \"pufferpost+api\"."
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: &str) {
    let error = PufferPostTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    assert_eq!(message, error.message());
}

#[rstest]
#[case::api(dsn("pufferpost+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        PufferPostTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
