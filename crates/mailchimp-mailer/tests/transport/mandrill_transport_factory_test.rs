//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Tests\Transport\MandrillTransportFactoryTest.php.
//!
//! Upstream: symfony/mailchimp-mailer Tests/Transport/MandrillTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_mailchimp_mailer::transport::{
    MandrillApiTransport, MandrillHttpTransport, MandrillSmtpTransport, MandrillTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct MandrillTransportFactoryTest;

impl AbstractTransportFactoryTestCase for MandrillTransportFactoryTest {
    /// `new MandrillTransportFactory(null, new MockHttpClient(), new
    /// NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(MandrillTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

fn client() -> symfony_mailer::transport::abstract_http_transport::SharedHttpClient {
    mock_client()
}

/// `new MandrillApiTransport(self::USER, $client, null, $logger)`.
fn api() -> MandrillApiTransport {
    MandrillApiTransport::new(USER, Some(client()), None, Some(Arc::new(NullLogger)))
        .expect("transport")
}

/// `new MandrillHttpTransport(self::USER, $client, null, $logger)`.
fn http() -> MandrillHttpTransport {
    MandrillHttpTransport::new(USER, Some(client()), None, Some(Arc::new(NullLogger)))
        .expect("transport")
}

/// `new MandrillSmtpTransport(self::USER, self::PASSWORD, null, $logger)`.
fn smtp() -> MandrillSmtpTransport {
    MandrillSmtpTransport::new(USER, PASSWORD, None, Some(Arc::new(NullLogger)))
}

/// The transports `createProvider()` expects.
enum Expected {
    Api(MandrillApiTransport),
    Http(MandrillHttpTransport),
    Smtp(MandrillSmtpTransport),
}

#[rstest]
#[case::mandrill(dsn("mandrill", "default", None, None, None, &[]), true)]
#[case::api(dsn("mandrill+api", "default", None, None, None, &[]), true)]
#[case::https(dsn("mandrill+https", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("mandrill+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("mandrill+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("mandrill+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, MandrillTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("mandrill+api", "default", Some(USER), None, None, &[]), Expected::Api(api()))]
#[case::api_host_port(
    dsn("mandrill+api", "example.com", Some(USER), Some(""), Some(8080), &[]),
    Expected::Api(api().set_host(Some("example.com")).set_port(Some(8080)))
)]
#[case::mandrill(dsn("mandrill", "default", Some(USER), None, None, &[]), Expected::Http(http()))]
#[case::https(dsn("mandrill+https", "default", Some(USER), None, None, &[]), Expected::Http(http()))]
#[case::https_host_port(
    dsn("mandrill+https", "example.com", Some(USER), Some(""), Some(8080), &[]),
    Expected::Http(http().set_host(Some("example.com")).set_port(Some(8080)))
)]
#[case::smtp(
    dsn("mandrill+smtp", "default", Some(USER), Some(PASSWORD), None, &[]),
    Expected::Smtp(smtp())
)]
#[case::smtps(
    dsn("mandrill+smtps", "default", Some(USER), Some(PASSWORD), None, &[]),
    Expected::Smtp(smtp())
)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = MandrillTransportFactoryTest;
    match expected {
        Expected::Api(expected) => {
            let transport = test
                .create::<MandrillApiTransport>(&dsn)
                .expect("a transport")
                .expect("a MandrillApiTransport");
            assert_eq!(expected, *transport);
        }
        Expected::Http(expected) => {
            let transport = test
                .create::<MandrillHttpTransport>(&dsn)
                .expect("a transport")
                .expect("a MandrillHttpTransport");
            assert_eq!(expected, *transport);
        }
        Expected::Smtp(expected) => {
            let transport = test
                .create::<MandrillSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a MandrillSmtpTransport");
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("mandrill+foo", "default", Some(USER), None, None, &[]),
    Some("The \"mandrill+foo\" scheme is not supported; supported schemes for mailer \"mandrill\" are: \"mandrill\", \"mandrill+api\", \"mandrill+https\", \"mandrill+smtp\", \"mandrill+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = MandrillTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::api(dsn("mandrill+api", "default", None, None, None, &[]))]
#[case::smtp(dsn("mandrill+smtp", "default", Some(USER), None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        MandrillTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[test]
fn testSmtpTransportRequiresTls() {
    for scheme in ["mandrill+smtp", "mandrill+smtps"] {
        let transport = MandrillTransportFactoryTest
            .create::<MandrillSmtpTransport>(&dsn(
                scheme,
                "default",
                Some(USER),
                Some(PASSWORD),
                None,
                &[],
            ))
            .expect("a transport")
            .expect("a MandrillSmtpTransport");
        assert!(transport.is_tls_required());
    }

    let transport: Arc<dyn Any + Send + Sync> = MandrillTransportFactoryTest
        .get_factory()
        .create(&dsn(
            "mandrill+smtp",
            "default",
            Some(USER),
            Some(PASSWORD),
            None,
            &[("require_tls", "false")],
        ))
        .expect("a transport");
    let Ok(transport) = transport.downcast::<MandrillSmtpTransport>() else {
        panic!("a MandrillSmtpTransport");
    };
    assert!(!transport.is_tls_required());
}
