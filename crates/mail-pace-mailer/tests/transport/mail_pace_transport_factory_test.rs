//! Port of Symfony\Component\Mailer\Bridge\MailPace\Tests\Transport\MailPaceTransportFactoryTest.php.
//!
//! Upstream: symfony/mail-pace-mailer Tests/Transport/MailPaceTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_mail_pace_mailer::transport::{
    MailPaceApiTransport, MailPaceSmtpTransport, MailPaceTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, USER, dsn};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct MailPaceTransportFactoryTest;

impl AbstractTransportFactoryTestCase for MailPaceTransportFactoryTest {
    /// `new MailPaceTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(MailPaceTransportFactory::new(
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
    Api(Option<&'static str>, Option<i64>),
    Smtp,
}

#[rstest]
#[case::api(dsn("mailpace+api", "default", None, None, None, &[]), true)]
#[case::mailpace(dsn("mailpace", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("mailpace+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("mailpace+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("mailpace+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, MailPaceTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("mailpace+api", "default", Some(USER), None, None, &[]), Expected::Api(None, None))]
#[case::api_host_port(
    dsn("mailpace+api", "example.com", Some(USER), Some(""), Some(8080), &[]),
    Expected::Api(Some("example.com"), Some(8080))
)]
#[case::mailpace(dsn("mailpace", "default", Some(USER), None, None, &[]), Expected::Smtp)]
#[case::smtp(dsn("mailpace+smtp", "default", Some(USER), None, None, &[]), Expected::Smtp)]
#[case::smtps(dsn("mailpace+smtps", "default", Some(USER), None, None, &[]), Expected::Smtp)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = MailPaceTransportFactoryTest;
    match expected {
        Expected::Api(host, port) => {
            let transport = test
                .create::<MailPaceApiTransport>(&dsn)
                .expect("a transport")
                .expect("a MailPaceApiTransport");
            let expected = MailPaceApiTransport::new(
                USER,
                Some(mock_client()),
                None,
                Some(Arc::new(NullLogger)),
            )
            .expect("transport")
            .set_host(host)
            .set_port(port);
            assert_eq!(expected, *transport);
        }
        Expected::Smtp => {
            let transport = test
                .create::<MailPaceSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a MailPaceSmtpTransport");
            let expected = MailPaceSmtpTransport::new(USER, None, Some(Arc::new(NullLogger)));
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("mailpace+foo", "default", Some(USER), None, None, &[]),
    Some("The \"mailpace+foo\" scheme is not supported; supported schemes for mailer \"mailpace\" are: \"mailpace\", \"mailpace+api\", \"mailpace+smtp\", \"mailpace+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = MailPaceTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::api(dsn("mailpace+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        MailPaceTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[test]
fn testSmtpTransportRequiresTls() {
    for scheme in ["mailpace", "mailpace+smtp", "mailpace+smtps"] {
        let transport = MailPaceTransportFactoryTest
            .create::<MailPaceSmtpTransport>(&dsn(scheme, "default", Some(USER), None, None, &[]))
            .expect("a transport")
            .expect("a MailPaceSmtpTransport");
        assert!(transport.is_tls_required());
    }

    let transport: Arc<dyn Any + Send + Sync> = MailPaceTransportFactoryTest
        .get_factory()
        .create(&dsn(
            "mailpace+smtp",
            "default",
            Some(USER),
            None,
            None,
            &[("require_tls", "false")],
        ))
        .expect("a transport");
    let Ok(transport) = transport.downcast::<MailPaceSmtpTransport>() else {
        panic!("a MailPaceSmtpTransport");
    };
    assert!(!transport.is_tls_required());
}
