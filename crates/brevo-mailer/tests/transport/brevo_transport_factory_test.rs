//! Port of Symfony\Component\Mailer\Bridge\Brevo\Tests\Transport\BrevoTransportFactoryTest.php.
//!
//! Upstream: symfony/brevo-mailer Tests/Transport/BrevoTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_brevo_mailer::transport::{
    BrevoApiTransport, BrevoSmtpTransport, BrevoTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct BrevoTransportFactoryTest;

impl AbstractTransportFactoryTestCase for BrevoTransportFactoryTest {
    /// `new BrevoTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(BrevoTransportFactory::new(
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
    Smtp(Option<i64>),
}

#[rstest]
#[case::brevo(dsn("brevo", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("brevo+smtp", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("brevo+smtp", "example.com", None, None, None, &[]), true)]
#[case::api(dsn("brevo+api", "default", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, BrevoTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::brevo(dsn("brevo", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp(None))]
#[case::smtp(dsn("brevo+smtp", "default", Some(USER), Some(PASSWORD), None, &[]), Expected::Smtp(None))]
#[case::smtp_port(dsn("brevo+smtp", "default", Some(USER), Some(PASSWORD), Some(465), &[]), Expected::Smtp(None))]
#[case::smtp_port_587(dsn("brevo+smtp", "default", Some(USER), Some(PASSWORD), Some(587), &[]), Expected::Smtp(Some(587)))]
#[case::api(dsn("brevo+api", "default", Some(USER), None, None, &[]), Expected::Api)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = BrevoTransportFactoryTest;
    match expected {
        Expected::Api => {
            let transport = test
                .create::<BrevoApiTransport>(&dsn)
                .expect("a transport")
                .expect("a BrevoApiTransport");
            let expected =
                BrevoApiTransport::new(USER, Some(mock_client()), None, Some(Arc::new(NullLogger)))
                    .expect("transport");
            assert_eq!(expected, *transport);
        }
        Expected::Smtp(port) => {
            let transport = test
                .create::<BrevoSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a BrevoSmtpTransport");
            let expected =
                BrevoSmtpTransport::new(USER, PASSWORD, None, Some(Arc::new(NullLogger)), port);
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("brevo+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"brevo+foo\" scheme is not supported; supported schemes for mailer \"brevo\" are: \"brevo\", \"brevo+smtp\", \"brevo+api\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = BrevoTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::smtp(dsn("brevo+smtp", "default", Some(USER), None, None, &[]))]
#[case::smtp_no_user(dsn("brevo+smtp", "default", None, Some(PASSWORD), None, &[]))]
#[case::api(dsn("brevo+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        BrevoTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[test]
fn testSmtpTransportRequiresTls() {
    let is_tls_required = |scheme: &str, options: &[(&str, &str)]| {
        BrevoTransportFactoryTest
            .create::<BrevoSmtpTransport>(&dsn(
                scheme,
                "default",
                Some(USER),
                Some(PASSWORD),
                Some(587),
                options,
            ))
            .expect("a transport")
            .expect("a BrevoSmtpTransport")
            .is_tls_required()
    };

    assert!(is_tls_required("brevo", &[]));
    assert!(is_tls_required("brevo+smtp", &[]));
    assert!(!is_tls_required("brevo+smtp", &[("require_tls", "false")]));
}
