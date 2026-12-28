//! Port of Symfony\Component\Mailer\Bridge\ZohoCpaas\Tests\Transport\ZohoCpaasTransportFactoryTest.php.
//!
//! Upstream: symfony/zoho-cpaas-mailer Tests/Transport/ZohoCpaasTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_zoho_cpaas_mailer::transport::{
    Server, ZohoCpaasApiTransport, ZohoCpaasSmtpTransport, ZohoCpaasTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct ZohoCpaasTransportFactoryTest;

impl AbstractTransportFactoryTestCase for ZohoCpaasTransportFactoryTest {
    /// `new ZohoCpaasTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(ZohoCpaasTransportFactory::new(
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
    Api(ZohoCpaasApiTransport),
    Smtp(ZohoCpaasSmtpTransport),
}

fn api(host: Option<&str>, port: Option<i64>) -> Expected {
    Expected::Api(
        ZohoCpaasApiTransport::new(USER, Some(mock_client()), None, Some(Arc::new(NullLogger)))
            .expect("transport")
            .set_host(host)
            .set_port(port),
    )
}

fn smtp(host: Option<&str>, port: Option<i64>, tls: Option<bool>) -> Expected {
    Expected::Smtp(ZohoCpaasSmtpTransport::new(
        USER,
        PASSWORD,
        Server { host, port, tls },
        None,
        Some(Arc::new(NullLogger)),
    ))
}

#[rstest]
#[case::zohocpaas(dsn("zohocpaas", "default", None, None, None, &[]), true)]
#[case::api(dsn("zohocpaas+api", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("zohocpaas+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("zohocpaas+smtps", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, ZohoCpaasTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::zohocpaas(dsn("zohocpaas", "default", Some(USER), None, None, &[]), api(None, None))]
#[case::api(dsn("zohocpaas+api", "default", Some(USER), None, None, &[]), api(None, None))]
#[case::api_host(dsn("zohocpaas+api", "cpaas.zoho.eu", Some(USER), None, None, &[]), api(Some("cpaas.zoho.eu"), None))]
#[case::api_host_port(dsn("zohocpaas+api", "example.com", Some(USER), None, Some(8080), &[]), api(Some("example.com"), Some(8080)))]
#[case::smtp(dsn("zohocpaas+smtp", "default", Some(USER), Some(PASSWORD), None, &[]), smtp(None, None, None))]
#[case::smtps(dsn("zohocpaas+smtps", "default", Some(USER), Some(PASSWORD), None, &[]), smtp(None, None, Some(true)))]
#[case::smtp_host(dsn("zohocpaas+smtp", "smtp.zeptomail.eu", Some(USER), Some(PASSWORD), None, &[]), smtp(Some("smtp.zeptomail.eu"), None, None))]
#[case::a_port_of_your_own(dsn("zohocpaas+smtp", "smtp.zeptomail.eu", Some(USER), Some(PASSWORD), Some(2525), &[]), smtp(Some("smtp.zeptomail.eu"), Some(2525), None))]
#[case::port_465_on_the_plain_scheme_is_tls_from_the_start(dsn("zohocpaas+smtp", "smtp.zeptomail.eu", Some(USER), Some(PASSWORD), Some(465), &[]), smtp(Some("smtp.zeptomail.eu"), Some(465), None))]
#[case::a_port_of_your_own_with_tls_from_the_start(dsn("zohocpaas+smtps", "smtp.zeptomail.eu", Some(USER), Some(PASSWORD), Some(2465), &[]), smtp(Some("smtp.zeptomail.eu"), Some(2465), Some(true)))]
#[case::smtps_host(dsn("zohocpaas+smtps", "smtp.zeptomail.eu", Some(USER), Some(PASSWORD), None, &[]), smtp(Some("smtp.zeptomail.eu"), None, Some(true)))]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = ZohoCpaasTransportFactoryTest;
    match expected {
        Expected::Api(expected) => assert_eq!(
            expected,
            *test
                .create::<ZohoCpaasApiTransport>(&dsn)
                .expect("a transport")
                .expect("a ZohoCpaasApiTransport")
        ),
        Expected::Smtp(expected) => assert_eq!(
            expected,
            *test
                .create::<ZohoCpaasSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a ZohoCpaasSmtpTransport")
        ),
    }
}

#[rstest]
#[case::foo(
    dsn("zohocpaas+foo", "default", Some(USER), None, None, &[]),
    "The \"zohocpaas+foo\" scheme is not supported; supported schemes for mailer \"zohocpaas\" are: \"zohocpaas\", \"zohocpaas+api\", \"zohocpaas+smtp\", \"zohocpaas+smtps\"."
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: &str) {
    let error = ZohoCpaasTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    assert_eq!(message, error.message());
}

#[rstest]
#[case::api(dsn("zohocpaas+api", "default", None, None, None, &[]))]
#[case::smtp_user(dsn("zohocpaas+smtp", "default", Some(USER), None, None, &[]))]
#[case::smtps_user(dsn("zohocpaas+smtps", "default", Some(USER), None, None, &[]))]
#[case::smtp(dsn("zohocpaas+smtp", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        ZohoCpaasTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[rstest]
#[case::zohocpaas_smtp("zohocpaas+smtp")]
#[case::zohocpaas_smtps("zohocpaas+smtps")]
fn testSmtpTransportRequiresTls(#[case] scheme: &str) {
    let is_tls_required = |scheme: &str, options: &[(&str, &str)]| {
        ZohoCpaasTransportFactoryTest
            .create::<ZohoCpaasSmtpTransport>(&dsn(
                scheme,
                "default",
                Some(USER),
                Some(PASSWORD),
                None,
                options,
            ))
            .expect("a transport")
            .expect("a ZohoCpaasSmtpTransport")
            .is_tls_required()
    };

    assert!(is_tls_required(scheme, &[]));
    assert!(!is_tls_required(
        "zohocpaas+smtp",
        &[("require_tls", "false")]
    ));
}
