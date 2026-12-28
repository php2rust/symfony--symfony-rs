//! Port of Symfony\Component\Mailer\Bridge\Mailtrap\Tests\Transport\MailtrapTransportFactoryTest.php.
//!
//! Upstream: symfony/mailtrap-mailer Tests/Transport/MailtrapTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_mailtrap_mailer::transport::{
    MailtrapApiTransport, MailtrapSmtpTransport, MailtrapTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, USER, dsn};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct MailtrapTransportFactoryTest;

impl AbstractTransportFactoryTestCase for MailtrapTransportFactoryTest {
    /// `new MailtrapTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(MailtrapTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

/// The transports `createProvider()` expects: the API transport's host,
/// port and inbox id, or the SMTP transport.
enum Expected {
    Api(Option<&'static str>, Option<i64>, Option<i64>),
    Smtp,
}

#[rstest]
#[case::api(dsn("mailtrap+api", "default", None, None, None, &[]), true)]
#[case::sandbox(dsn("mailtrap+sandbox", "default", None, None, None, &[]), true)]
#[case::mailtrap(dsn("mailtrap", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("mailtrap+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("mailtrap+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("mailtrap+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, MailtrapTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("mailtrap+api", "default", Some(USER), None, None, &[]), Expected::Api(None, None, None))]
#[case::api_host_port(
    dsn("mailtrap+api", "example.com", Some(USER), Some(""), Some(8080), &[]),
    Expected::Api(Some("example.com"), Some(8080), None)
)]
#[case::sandbox(
    dsn("mailtrap+sandbox", "default", Some(USER), None, None, &[("inboxId", "123456")]),
    Expected::Api(None, None, Some(123_456))
)]
#[case::sandbox_host_port(
    dsn("mailtrap+sandbox", "example.com", Some(USER), None, Some(8080), &[("inboxId", "123456")]),
    Expected::Api(Some("example.com"), Some(8080), Some(123_456))
)]
#[case::mailtrap(dsn("mailtrap", "default", Some(USER), None, None, &[]), Expected::Smtp)]
#[case::smtp(dsn("mailtrap+smtp", "default", Some(USER), None, None, &[]), Expected::Smtp)]
#[case::smtps(dsn("mailtrap+smtps", "default", Some(USER), None, None, &[]), Expected::Smtp)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = MailtrapTransportFactoryTest;
    match expected {
        Expected::Api(host, port, inbox_id) => {
            let transport = test
                .create::<MailtrapApiTransport>(&dsn)
                .expect("a transport")
                .expect("a MailtrapApiTransport");
            let expected = MailtrapApiTransport::new(
                USER,
                Some(mock_client()),
                None,
                Some(Arc::new(NullLogger)),
                inbox_id,
            )
            .expect("transport")
            .set_host(host)
            .set_port(port);
            assert_eq!(expected, *transport);
        }
        Expected::Smtp => {
            let transport = test
                .create::<MailtrapSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a MailtrapSmtpTransport");
            let expected = MailtrapSmtpTransport::new(USER, None, Some(Arc::new(NullLogger)));
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("mailtrap+foo", "default", Some(USER), None, None, &[]),
    Some("The \"mailtrap+foo\" scheme is not supported; supported schemes for mailer \"mailtrap\" are: \"mailtrap\", \"mailtrap+api\", \"mailtrap+sandbox\", \"mailtrap+smtp\", \"mailtrap+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = MailtrapTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::api(dsn("mailtrap+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        MailtrapTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[rstest]
#[case::mailtrap("mailtrap")]
#[case::smtp("mailtrap+smtp")]
#[case::smtps("mailtrap+smtps")]
fn testSmtpTransportRequiresTls(#[case] scheme: &str) {
    let transport = MailtrapTransportFactoryTest
        .create::<MailtrapSmtpTransport>(&dsn(scheme, "default", Some(USER), None, None, &[]))
        .expect("a transport")
        .expect("a MailtrapSmtpTransport");
    assert!(transport.is_tls_required());

    let transport: Arc<dyn Any + Send + Sync> = MailtrapTransportFactoryTest
        .get_factory()
        .create(&dsn(
            "mailtrap+smtp",
            "default",
            Some(USER),
            None,
            None,
            &[("require_tls", "false")],
        ))
        .expect("a transport");
    let Ok(transport) = transport.downcast::<MailtrapSmtpTransport>() else {
        panic!("a MailtrapSmtpTransport");
    };
    assert!(!transport.is_tls_required());
}
