//! Port of Symfony\Component\Mailer\Bridge\Infobip\Tests\Transport\InfobipApiTransportFactoryTest.php.
//!
//! Upstream: symfony/infobip-mailer Tests/Transport/InfobipApiTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_infobip_mailer::transport::{
    InfobipApiTransport, InfobipSmtpTransport, InfobipTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct InfobipApiTransportFactoryTest;

impl AbstractTransportFactoryTestCase for InfobipApiTransportFactoryTest {
    /// `new InfobipTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(InfobipTransportFactory::new(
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
    Api(Option<i64>),
    Smtp,
}

#[rstest]
#[case::api(dsn("infobip+api", "default", None, None, None, &[]), true)]
#[case::infobip(dsn("infobip", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("infobip+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("infobip+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("infobip+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, InfobipApiTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("infobip+api", "example.com", Some(PASSWORD), None, None, &[]), Expected::Api(None))]
#[case::api_port(
    dsn("infobip+api", "example.com", Some(PASSWORD), None, Some(8080), &[]),
    Expected::Api(Some(8080))
)]
#[case::infobip(dsn("infobip", "default", Some(PASSWORD), None, None, &[]), Expected::Smtp)]
#[case::smtp(dsn("infobip+smtp", "default", Some(PASSWORD), None, None, &[]), Expected::Smtp)]
#[case::smtps(dsn("infobip+smtps", "default", Some(PASSWORD), None, None, &[]), Expected::Smtp)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = InfobipApiTransportFactoryTest;
    match expected {
        Expected::Api(port) => {
            let transport = test
                .create::<InfobipApiTransport>(&dsn)
                .expect("a transport")
                .expect("an InfobipApiTransport");
            let expected = InfobipApiTransport::new(
                PASSWORD,
                Some(mock_client()),
                None,
                Some(Arc::new(NullLogger)),
            )
            .expect("transport")
            .set_host(Some("example.com"))
            .set_port(port);
            assert_eq!(expected, *transport);
        }
        Expected::Smtp => {
            let transport = test
                .create::<InfobipSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("an InfobipSmtpTransport");
            let expected = InfobipSmtpTransport::new(PASSWORD, None, Some(Arc::new(NullLogger)));
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("infobip+foo", "infobip", Some(USER), Some(PASSWORD), None, &[]),
    Some("The \"infobip+foo\" scheme is not supported; supported schemes for mailer \"infobip\" are: \"infobip\", \"infobip+api\", \"infobip+smtp\", \"infobip+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = InfobipApiTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::smtp(dsn("infobip+smtp", "default", None, None, None, &[]))]
#[case::api(dsn("infobip+api", "default", None, None, None, &[]))]
#[case::api_default_host(dsn("infobip+api", "default", Some(PASSWORD), None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        InfobipApiTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[test]
fn testSmtpTransportRequiresTls() {
    let factory = InfobipApiTransportFactoryTest.get_factory();

    for scheme in ["infobip", "infobip+smtp", "infobip+smtps"] {
        let transport = InfobipApiTransportFactoryTest
            .create::<InfobipSmtpTransport>(&dsn(
                scheme,
                "default",
                Some(PASSWORD),
                None,
                None,
                &[],
            ))
            .expect("a transport")
            .expect("an InfobipSmtpTransport");
        assert!(transport.is_tls_required());
    }

    let transport = factory
        .create(&dsn(
            "infobip+smtp",
            "default",
            Some(PASSWORD),
            None,
            None,
            &[("require_tls", "false")],
        ))
        .expect("a transport");
    let transport: Arc<dyn std::any::Any + Send + Sync> = transport;
    let Ok(transport) = transport.downcast::<InfobipSmtpTransport>() else {
        panic!("an InfobipSmtpTransport");
    };
    assert!(!transport.is_tls_required());
}
