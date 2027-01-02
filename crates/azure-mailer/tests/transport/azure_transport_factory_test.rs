//! Port of Symfony\Component\Mailer\Bridge\Azure\Tests\Transport\AzureTransportFactoryTest.php.
//!
//! Upstream: symfony/azure-mailer Tests/Transport/AzureTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_azure_mailer::transport::{AzureApiTransport, AzureTransportFactory};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct AzureTransportFactoryTest;

impl AbstractTransportFactoryTestCase for AzureTransportFactoryTest {
    /// `new AzureTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(AzureTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

/// `new AzureApiTransport(self::PASSWORD, self::USER, false, '2023-03-31',
/// new MockHttpClient(), null, new NullLogger())`.
fn api_transport() -> AzureApiTransport {
    AzureApiTransport::new(
        PASSWORD,
        USER,
        false,
        "2023-03-31",
        Some(mock_client()),
        None,
        Some(Arc::new(NullLogger)),
    )
    .expect("transport")
}

#[rstest]
#[case::azure(dsn("azure", "default", None, None, None, &[]), true)]
#[case::api(dsn("azure+api", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, AzureTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::azure(dsn("azure", "default", Some(USER), Some(PASSWORD), None, &[]), None, None)]
#[case::azure_host(
    dsn("azure", "ACS_RESOURCE_NAME", Some(USER), Some(PASSWORD), None, &[]),
    Some("ACS_RESOURCE_NAME"), None
)]
#[case::api(dsn("azure+api", "default", Some(USER), Some(PASSWORD), None, &[]), None, None)]
#[case::api_host(
    dsn("azure+api", "ACS_RESOURCE_NAME", Some(USER), Some(PASSWORD), None, &[]),
    Some("ACS_RESOURCE_NAME"), None
)]
#[case::api_host_port(
    dsn("azure+api", "example.com", Some(USER), Some(PASSWORD), Some(8080), &[]),
    Some("example.com"),
    Some(8080)
)]
fn testCreate(#[case] dsn: Dsn, #[case] host: Option<&str>, #[case] port: Option<i64>) {
    let transport = AzureTransportFactoryTest
        .create::<AzureApiTransport>(&dsn)
        .expect("a transport")
        .expect("an AzureApiTransport");
    assert_eq!(api_transport().set_host(host).set_port(port), *transport);
}

#[rstest]
#[case::foo(
    dsn("azure+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"azure+foo\" scheme is not supported; supported schemes for mailer \"azure\" are: \"azure\", \"azure+api\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = AzureTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::azure(dsn("azure", "default", None, None, None, &[]))]
#[case::azure_user(dsn("azure", "default", Some(USER), None, None, &[]))]
#[case::azure_password(dsn("azure", "default", None, Some(PASSWORD), None, &[]))]
#[case::api(dsn("azure+api", "default", None, None, None, &[]))]
#[case::api_user(dsn("azure+api", "default", Some(USER), None, None, &[]))]
#[case::api_password(dsn("azure+api", "default", None, Some(PASSWORD), None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        AzureTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
