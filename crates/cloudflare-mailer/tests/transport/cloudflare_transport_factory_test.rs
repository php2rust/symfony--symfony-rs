//! Port of Symfony\Component\Mailer\Bridge\Cloudflare\Tests\Transport\CloudflareTransportFactoryTest.php.
//!
//! Upstream: symfony/cloudflare-mailer Tests/Transport/CloudflareTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_cloudflare_mailer::transport::{
    CloudflareApiTransport, CloudflareSmtpTransport, CloudflareTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct CloudflareTransportFactoryTest;

impl AbstractTransportFactoryTestCase for CloudflareTransportFactoryTest {
    /// `new CloudflareTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(CloudflareTransportFactory::new(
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
    Api(CloudflareApiTransport),
    Smtp(CloudflareSmtpTransport),
}

fn api(host: Option<&str>) -> Expected {
    Expected::Api(
        CloudflareApiTransport::new(
            USER,
            PASSWORD,
            Some(mock_client()),
            None,
            Some(Arc::new(NullLogger)),
        )
        .expect("transport")
        .set_host(host),
    )
}

fn smtp() -> Expected {
    Expected::Smtp(CloudflareSmtpTransport::new(
        PASSWORD,
        None,
        Some(Arc::new(NullLogger)),
    ))
}

#[rstest]
#[case::cloudflare(dsn("cloudflare", "default", None, None, None, &[]), true)]
#[case::api(dsn("cloudflare+api", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("cloudflare+smtp", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, CloudflareTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::cloudflare(dsn("cloudflare", "default", Some(USER), Some(PASSWORD), None, &[]), api(None))]
#[case::cloudflare_host(dsn("cloudflare", "CLOUDFLARE_HOST", Some(USER), Some(PASSWORD), None, &[]), api(Some("CLOUDFLARE_HOST")))]
#[case::api(dsn("cloudflare+api", "default", Some(USER), Some(PASSWORD), None, &[]), api(None))]
#[case::api_host(dsn("cloudflare+api", "CLOUDFLARE_HOST", Some(USER), Some(PASSWORD), None, &[]), api(Some("CLOUDFLARE_HOST")))]
#[case::smtp(dsn("cloudflare+smtp", "default", None, Some(PASSWORD), None, &[]), smtp())]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = CloudflareTransportFactoryTest;
    match expected {
        Expected::Api(expected) => assert_eq!(
            expected,
            *test
                .create::<CloudflareApiTransport>(&dsn)
                .expect("a transport")
                .expect("a CloudflareApiTransport")
        ),
        Expected::Smtp(expected) => assert_eq!(
            expected,
            *test
                .create::<CloudflareSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a CloudflareSmtpTransport")
        ),
    }
}

#[rstest]
#[case::foo(
    dsn("cloudflare+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    "The \"cloudflare+foo\" scheme is not supported; supported schemes for mailer \"cloudflare\" are: \"cloudflare\", \"cloudflare+api\", \"cloudflare+smtp\"."
)]
#[case::foo_no_user(
    dsn("cloudflare+foo", "default", None, None, None, &[]),
    "The \"cloudflare+foo\" scheme is not supported; supported schemes for mailer \"cloudflare\" are: \"cloudflare\", \"cloudflare+api\", \"cloudflare+smtp\"."
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: &str) {
    let error = CloudflareTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    assert_eq!(message, error.message());
}

#[rstest]
#[case::cloudflare(dsn("cloudflare", "default", None, None, None, &[]))]
#[case::cloudflare_user(dsn("cloudflare", "default", Some(USER), None, None, &[]))]
#[case::cloudflare_password(dsn("cloudflare", "default", None, Some(PASSWORD), None, &[]))]
#[case::api(dsn("cloudflare+api", "default", None, None, None, &[]))]
#[case::api_user(dsn("cloudflare+api", "default", Some(USER), None, None, &[]))]
#[case::api_password(dsn("cloudflare+api", "default", None, Some(PASSWORD), None, &[]))]
#[case::smtp(dsn("cloudflare+smtp", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        CloudflareTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
