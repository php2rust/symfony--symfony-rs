//! Port of Symfony\Component\Mailer\Bridge\Google\Tests\Transport\GmailTransportFactoryTest.php.
//!
//! Upstream: symfony/google-mailer Tests/Transport/GmailTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_google_mailer::transport::{
    GmailApiTransport, GmailSmtpTransport, GmailTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

use crate::support::PRIVATE_KEY;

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
#[case::api(dsn("gmail+api", "default", None, None, None, &[]), true)]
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

#[test]
fn testCreateGmailApiTransport() {
    let private_key = php2rs_compatibility_tools::value::base64::encode(PRIVATE_KEY.as_bytes());
    let transport = GmailTransportFactoryTest
        .create::<GmailApiTransport>(&dsn(
            "gmail+api",
            "default",
            Some("service@example.iam.gserviceaccount.com"),
            Some(&private_key),
            None,
            &[("user", "sender@example.com")],
        ))
        .expect("a transport")
        .expect("a GmailApiTransport");

    assert_eq!("gmail+api://sender@example.com", transport.to_string());
}

#[rstest]
#[case::foo(
    dsn("gmail+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"gmail+foo\" scheme is not supported; supported schemes for mailer \"gmail\" are: \"gmail\", \"gmail+smtp\", \"gmail+smtps\", \"gmail+api\".")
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
#[case::api_no_user_option(dsn("gmail+api", "default", Some("service@example.com"), Some("key"), None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        GmailTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
