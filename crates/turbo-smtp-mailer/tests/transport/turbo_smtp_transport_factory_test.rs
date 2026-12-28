//! Port of Symfony\Component\Mailer\Bridge\TurboSmtp\Tests\Transport\TurboSmtpTransportFactoryTest.php.
//!
//! Upstream: symfony/turbo-smtp-mailer Tests/Transport/TurboSmtpTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_turbo_smtp_mailer::transport::{
    TurboSmtpApiTransport, TurboSmtpSmtpTransport, TurboSmtpTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct TurboSmtpTransportFactoryTest;

impl AbstractTransportFactoryTestCase for TurboSmtpTransportFactoryTest {
    /// `new TurboSmtpTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(TurboSmtpTransportFactory::new(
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
    Api(TurboSmtpApiTransport),
    Smtp(TurboSmtpSmtpTransport),
}

fn api(host: Option<&str>, port: Option<i64>) -> Expected {
    Expected::Api(
        TurboSmtpApiTransport::new(
            USER,
            PASSWORD,
            Some(mock_client()),
            None,
            Some(Arc::new(NullLogger)),
        )
        .expect("transport")
        .set_host(host)
        .set_port(port),
    )
}

fn smtp(host: &str) -> Expected {
    Expected::Smtp(TurboSmtpSmtpTransport::new(
        host,
        USER,
        PASSWORD,
        None,
        Some(Arc::new(NullLogger)),
    ))
}

#[rstest]
#[case::api(dsn("turbosmtp+api", "default", None, None, None, &[]), true)]
#[case::turbosmtp(dsn("turbosmtp", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("turbosmtp+smtp", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, TurboSmtpTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("turbosmtp+api", "default", Some(USER), Some(PASSWORD), None, &[]), api(None, None))]
#[case::api_host(dsn("turbosmtp+api", "api.eu.turbo-smtp.com", Some(USER), Some(PASSWORD), None, &[]), api(Some("api.eu.turbo-smtp.com"), None))]
#[case::api_host_port(dsn("turbosmtp+api", "example.com", Some(USER), Some(PASSWORD), Some(8080), &[]), api(Some("example.com"), Some(8080)))]
#[case::smtp(dsn("turbosmtp+smtp", "default", Some(USER), Some(PASSWORD), None, &[]), smtp("pro.turbo-smtp.com"))]
#[case::smtp_host(dsn("turbosmtp+smtp", "pro.eu.turbo-smtp.com", Some(USER), Some(PASSWORD), None, &[]), smtp("pro.eu.turbo-smtp.com"))]
#[case::turbosmtp(dsn("turbosmtp", "default", Some(USER), Some(PASSWORD), None, &[]), smtp("pro.turbo-smtp.com"))]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = TurboSmtpTransportFactoryTest;
    match expected {
        Expected::Api(expected) => assert_eq!(
            expected,
            *test
                .create::<TurboSmtpApiTransport>(&dsn)
                .expect("a transport")
                .expect("a TurboSmtpApiTransport")
        ),
        Expected::Smtp(expected) => assert_eq!(
            expected,
            *test
                .create::<TurboSmtpSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a TurboSmtpSmtpTransport")
        ),
    }
}

#[rstest]
#[case::foo(
    dsn("turbosmtp+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    "The \"turbosmtp+foo\" scheme is not supported; supported schemes for mailer \"turbosmtp\" are: \"turbosmtp\", \"turbosmtp+api\", \"turbosmtp+smtp\"."
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: &str) {
    let error = TurboSmtpTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    assert_eq!(message, error.message());
}

#[rstest]
#[case::api(dsn("turbosmtp+api", "default", None, None, None, &[]))]
#[case::api_user(dsn("turbosmtp+api", "default", Some(USER), None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        TurboSmtpTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[rstest]
#[case::turbosmtp("turbosmtp")]
#[case::turbosmtp_smtp("turbosmtp+smtp")]
fn testSmtpTransportRequiresTls(#[case] scheme: &str) {
    let is_tls_required = |scheme: &str, options: &[(&str, &str)]| {
        TurboSmtpTransportFactoryTest
            .create::<TurboSmtpSmtpTransport>(&dsn(
                scheme,
                "default",
                Some(USER),
                Some(PASSWORD),
                None,
                options,
            ))
            .expect("a transport")
            .expect("a TurboSmtpSmtpTransport")
            .is_tls_required()
    };

    assert!(is_tls_required(scheme, &[]));
    assert!(!is_tls_required(
        "turbosmtp+smtp",
        &[("require_tls", "false")]
    ));
}
