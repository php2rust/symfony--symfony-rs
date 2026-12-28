//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Tests\Transport\AhaSendTransportFactoryTest.php.
//!
//! Upstream: symfony/aha-send-mailer Tests/Transport/AhaSendTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_aha_send_mailer::transport::{
    AhaSendApiTransport, AhaSendSmtpTransport, AhaSendTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct AhaSendTransportFactoryTest;

impl AbstractTransportFactoryTestCase for AhaSendTransportFactoryTest {
    /// `new AhaSendTransportFactory(null, new MockHttpClient(), new
    /// NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(AhaSendTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

/// `new AhaSendApiTransport(self::USER, new MockHttpClient(), null,
/// $logger)`.
fn api() -> AhaSendApiTransport {
    api_of(None)
}

/// [`api`] with an account id.
fn api_of(account_id: Option<&str>) -> AhaSendApiTransport {
    AhaSendApiTransport::new(
        USER,
        Some(mock_client()),
        None,
        Some(Arc::new(NullLogger)),
        account_id,
    )
    .expect("transport")
}

/// The transports `createProvider()` expects.
enum Expected {
    Api(AhaSendApiTransport),
    Smtp(AhaSendSmtpTransport),
}

#[rstest]
#[case::api(dsn("ahasend+api", "default", None, None, None, &[]), true)]
#[case::ahasend(dsn("ahasend", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("ahasend+smtp", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("ahasend+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, AhaSendTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("ahasend+api", "default", Some(USER), None, None, &[]), Expected::Api(api()))]
#[case::api_account_id(
    dsn("ahasend+api", "default", Some(USER), Some("ACCOUNT_ID"), None, &[]),
    Expected::Api(api_of(Some("ACCOUNT_ID")))
)]
#[case::api_host_port(
    dsn("ahasend+api", "example.com", Some(USER), Some(""), Some(8080), &[]),
    Expected::Api(api().set_host(Some("example.com")).set_port(Some(8080)))
)]
#[case::api_message_stream(
    dsn("ahasend+api", "example.com", Some(USER), Some(""), Some(8080), &[("message_stream", "broadcasts")]),
    Expected::Api(api().set_host(Some("example.com")).set_port(Some(8080)))
)]
#[case::ahasend(
    dsn("ahasend", "default", Some(USER), Some(PASSWORD), None, &[]),
    Expected::Smtp(AhaSendSmtpTransport::new(USER, PASSWORD, None, Some(Arc::new(NullLogger))))
)]
#[case::smtp(
    dsn("ahasend+smtp", "default", Some(USER), Some(PASSWORD), None, &[]),
    Expected::Smtp(AhaSendSmtpTransport::new(USER, PASSWORD, None, Some(Arc::new(NullLogger))))
)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = AhaSendTransportFactoryTest;
    match expected {
        Expected::Api(expected) => {
            let transport = test
                .create::<AhaSendApiTransport>(&dsn)
                .expect("a transport")
                .expect("an AhaSendApiTransport");
            assert_eq!(expected, *transport);
        }
        Expected::Smtp(expected) => {
            let transport = test
                .create::<AhaSendSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("an AhaSendSmtpTransport");
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("ahasend+foo", "default", Some(USER), None, None, &[]),
    Some("The \"ahasend+foo\" scheme is not supported; supported schemes for mailer \"ahasend\" are: \"ahasend\", \"ahasend+api\", \"ahasend+smtp\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = AhaSendTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::api(dsn("ahasend+api", "default", None, None, None, &[]))]
#[case::smtp(dsn("ahasend+smtp", "default", Some(USER), None, None, &[]))]
#[case::ahasend(dsn("ahasend", "default", Some(USER), None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        AhaSendTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[test]
fn testSmtpTransportRequiresTls() {
    for scheme in ["ahasend", "ahasend+smtp"] {
        let transport = AhaSendTransportFactoryTest
            .create::<AhaSendSmtpTransport>(&dsn(
                scheme,
                "default",
                Some(USER),
                Some(PASSWORD),
                None,
                &[],
            ))
            .expect("a transport")
            .expect("an AhaSendSmtpTransport");
        assert!(transport.is_tls_required());
    }

    let transport: Arc<dyn Any + Send + Sync> = AhaSendTransportFactoryTest
        .get_factory()
        .create(&dsn(
            "ahasend+smtp",
            "default",
            Some(USER),
            Some(PASSWORD),
            None,
            &[("require_tls", "false")],
        ))
        .expect("a transport");
    let Ok(transport) = transport.downcast::<AhaSendSmtpTransport>() else {
        panic!("an AhaSendSmtpTransport");
    };
    assert!(!transport.is_tls_required());
}
