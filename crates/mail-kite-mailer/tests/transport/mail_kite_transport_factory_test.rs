//! Port of Symfony\Component\Mailer\Bridge\MailKite\Tests\Transport\MailKiteTransportFactoryTest.php.
//!
//! Upstream: symfony/mail-kite-mailer Tests/Transport/MailKiteTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_mail_kite_mailer::transport::{
    MailKiteApiTransport, MailKiteSmtpTransport, MailKiteTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, USER, dsn};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct MailKiteTransportFactoryTest;

impl AbstractTransportFactoryTestCase for MailKiteTransportFactoryTest {
    /// `new MailKiteTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(MailKiteTransportFactory::new(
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
    Api(MailKiteApiTransport),
    Smtp(MailKiteSmtpTransport),
}

fn api(host: Option<&str>, port: Option<i64>) -> Expected {
    Expected::Api(
        MailKiteApiTransport::new(USER, Some(mock_client()), None, Some(Arc::new(NullLogger)))
            .expect("transport")
            .set_host(host)
            .set_port(port),
    )
}

fn smtp(tls: bool) -> Expected {
    Expected::Smtp(MailKiteSmtpTransport::new(
        USER,
        tls,
        None,
        Some(Arc::new(NullLogger)),
    ))
}

#[rstest]
#[case::mailkite(dsn("mailkite", "default", None, None, None, &[]), true)]
#[case::api(dsn("mailkite+api", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("mailkite+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("mailkite+smtps", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, MailKiteTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("mailkite+api", "default", Some(USER), None, None, &[]), api(None, None))]
#[case::api_host(dsn("mailkite+api", "example.com", Some(USER), None, None, &[]), api(Some("example.com"), None))]
#[case::api_host_port(dsn("mailkite+api", "example.com", Some(USER), None, Some(8080), &[]), api(Some("example.com"), Some(8080)))]
#[case::mailkite(dsn("mailkite", "default", Some(USER), None, None, &[]), smtp(false))]
#[case::smtp(dsn("mailkite+smtp", "default", Some(USER), None, None, &[]), smtp(false))]
#[case::smtps(dsn("mailkite+smtps", "default", Some(USER), None, None, &[]), smtp(true))]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = MailKiteTransportFactoryTest;
    match expected {
        Expected::Api(expected) => assert_eq!(
            expected,
            *test
                .create::<MailKiteApiTransport>(&dsn)
                .expect("a transport")
                .expect("a MailKiteApiTransport")
        ),
        Expected::Smtp(expected) => assert_eq!(
            expected,
            *test
                .create::<MailKiteSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a MailKiteSmtpTransport")
        ),
    }
}

#[rstest]
#[case::foo(
    dsn("mailkite+foo", "default", None, None, None, &[]),
    "The \"mailkite+foo\" scheme is not supported; supported schemes for mailer \"mailkite\" are: \"mailkite\", \"mailkite+api\", \"mailkite+smtp\", \"mailkite+smtps\"."
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: &str) {
    let error = MailKiteTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    assert_eq!(message, error.message());
}

#[rstest]
#[case::api(dsn("mailkite+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        MailKiteTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[rstest]
#[case::mailkite("mailkite")]
#[case::mailkite_smtp("mailkite+smtp")]
#[case::mailkite_smtps("mailkite+smtps")]
fn testSmtpTransportRequiresTls(#[case] scheme: &str) {
    let is_tls_required = |scheme: &str, options: &[(&str, &str)]| {
        MailKiteTransportFactoryTest
            .create::<MailKiteSmtpTransport>(&dsn(
                scheme,
                "default",
                Some(USER),
                None,
                None,
                options,
            ))
            .expect("a transport")
            .expect("a MailKiteSmtpTransport")
            .is_tls_required()
    };

    assert!(is_tls_required(scheme, &[]));
    assert!(!is_tls_required(
        "mailkite+smtp",
        &[("require_tls", "false")]
    ));
}
