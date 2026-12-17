//! Port of Symfony\Component\Mailer\Bridge\Google\Tests\Transport\GmailTransportFactoryTest.php.
//!
//! Upstream: symfony/google-mailer Tests/Transport/GmailTransportFactoryTest.php

use std::sync::Arc;

use psr_log::NullLogger;
use rstest::rstest;
use symfony_google_mailer::transport::{GmailSmtpTransport, GmailTransportFactory};
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct GmailTransportFactoryTest;

impl AbstractTransportFactoryTestCase for GmailTransportFactoryTest {
    /// `new GmailTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(GmailTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

#[rstest]
#[case::gmail(dsn("gmail", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("gmail+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("gmail+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("gmail+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, GmailTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::gmail(dsn("gmail", "default", Some(USER), Some(PASSWORD), None, &[]))]
#[case::smtp(dsn("gmail+smtp", "default", Some(USER), Some(PASSWORD), None, &[]))]
#[case::smtps(dsn("gmail+smtps", "default", Some(USER), Some(PASSWORD), None, &[]))]
fn testCreate(#[case] dsn: Dsn) {
    let transport = GmailTransportFactoryTest
        .create::<GmailSmtpTransport>(&dsn)
        .expect("a transport")
        .expect("a GmailSmtpTransport");
    let expected = GmailSmtpTransport::new(USER, PASSWORD, None, Some(Arc::new(NullLogger)));
    assert_eq!(expected, *transport);
}

#[rstest]
#[case::foo(
    dsn("gmail+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"gmail+foo\" scheme is not supported; supported schemes for mailer \"gmail\" are: \"gmail\", \"gmail+smtp\", \"gmail+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = GmailTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::no_password(dsn("gmail+smtp", "default", Some(USER), None, None, &[]))]
#[case::no_user(dsn("gmail+smtp", "default", None, Some(PASSWORD), None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        GmailTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
