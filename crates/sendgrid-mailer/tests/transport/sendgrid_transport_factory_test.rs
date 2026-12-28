//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\Tests\Transport\SendgridTransportFactoryTest.php.
//!
//! Upstream: symfony/sendgrid-mailer Tests/Transport/SendgridTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_sendgrid_mailer::transport::{
    SendgridApiTransport, SendgridSmtpTransport, SendgridTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, USER, dsn};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct SendgridTransportFactoryTest;

impl AbstractTransportFactoryTestCase for SendgridTransportFactoryTest {
    /// `new SendgridTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(SendgridTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

/// The transports `createProvider()` expects: the API transport's host,
/// port and region, or the SMTP transport.
enum Expected {
    Api(Option<&'static str>, Option<i64>, Option<&'static str>),
    Smtp,
}

#[rstest]
#[case::api(dsn("sendgrid+api", "default", None, None, None, &[]), true)]
#[case::sendgrid(dsn("sendgrid", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("sendgrid+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("sendgrid+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("sendgrid+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, SendgridTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("sendgrid+api", "default", Some(USER), None, None, &[]), Expected::Api(None, None, None))]
#[case::api_region(
    dsn("sendgrid+api", "default", Some(USER), Some(""), None, &[("region", "eu")]),
    Expected::Api(None, None, Some("eu"))
)]
#[case::api_host_port(
    dsn("sendgrid+api", "example.com", Some(USER), Some(""), Some(8080), &[]),
    Expected::Api(Some("example.com"), Some(8080), None)
)]
#[case::sendgrid(dsn("sendgrid", "default", Some(USER), None, None, &[]), Expected::Smtp)]
#[case::smtp(dsn("sendgrid+smtp", "default", Some(USER), None, None, &[]), Expected::Smtp)]
#[case::smtps(dsn("sendgrid+smtps", "default", Some(USER), None, None, &[]), Expected::Smtp)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = SendgridTransportFactoryTest;
    match expected {
        Expected::Api(host, port, region) => {
            let transport = test
                .create::<SendgridApiTransport>(&dsn)
                .expect("a transport")
                .expect("a SendgridApiTransport");
            let expected = SendgridApiTransport::new(
                USER,
                Some(mock_client()),
                None,
                Some(Arc::new(NullLogger)),
                region.map(ToOwned::to_owned),
            )
            .expect("transport")
            .set_host(host)
            .set_port(port);
            assert_eq!(expected, *transport);
        }
        Expected::Smtp => {
            let transport = test
                .create::<SendgridSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a SendgridSmtpTransport");
            let expected = SendgridSmtpTransport::new(USER, None, Some(Arc::new(NullLogger)), None);
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("sendgrid+foo", "sendgrid", Some(USER), None, None, &[]),
    Some("The \"sendgrid+foo\" scheme is not supported; supported schemes for mailer \"sendgrid\" are: \"sendgrid\", \"sendgrid+api\", \"sendgrid+smtp\", \"sendgrid+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = SendgridTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::api(dsn("sendgrid+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        SendgridTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
