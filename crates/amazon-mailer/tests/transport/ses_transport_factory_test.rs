//! Port of Symfony\Component\Mailer\Bridge\Amazon\Tests\Transport\SesTransportFactoryTest.php.
//!
//! Upstream: symfony/amazon-mailer Tests/Transport/SesTransportFactoryTest.php

use std::sync::{Arc, LazyLock};

use php2rs_rustfony_amazon_mailer::transport::{
    SesApiAsyncAwsTransport, SesHttpAsyncAwsTransport, SesSmtpTransport, SesTransportFactory,
};
use psr_log::{LoggerInterface, NullLogger};
use rstest::rstest;
use symfony_mailer::SharedMessage;
use symfony_mailer::test::api::{at, callback_client, string_of};
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER, dsn,
};
use symfony_mailer::transport::abstract_http_transport::SharedHttpClient;
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};
use symfony_mime::Email;

use crate::support::{configuration, hello_email, message_id_response, options};

/// The `MockHttpClient` of the factory and of the expected transports
/// (`assertEquals()` compares the client).
static CLIENT: LazyLock<SharedHttpClient> = LazyLock::new(symfony_mailer::test::api::mock_client);

struct SesTransportFactoryTest;

impl AbstractTransportFactoryTestCase for SesTransportFactoryTest {
    /// `new SesTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(SesTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(Arc::clone(&CLIENT)),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

fn logger() -> Arc<dyn LoggerInterface> {
    Arc::new(NullLogger)
}

/// `new SesClient(Configuration::create(['accessKeyId' => USER,
/// 'accessKeySecret' => PASSWORD, ...]), null, $client, $logger)`; a
/// `tenant` in `extra` is the transport's ([`tenant`]).
fn client(extra: &[(&str, &str)]) -> async_aws_ses::SesClient {
    let mut strings = vec![("accessKeyId", USER), ("accessKeySecret", PASSWORD)];
    strings.extend(extra.iter().filter(|(name, _)| *name != "tenant"));
    // without 'sharedConfigFile' => false
    let all = options(&strings);
    async_aws_ses::SesClient::new(
        configuration(&all[1..]),
        None,
        Some(Arc::clone(&CLIENT)),
        Some(logger()),
    )
    .unwrap()
}

/// The argument of the expected transport's `setTenant()`.
fn tenant(extra: &[(&'static str, &'static str)]) -> Option<&'static str> {
    extra
        .iter()
        .find_map(|(name, value)| (*name == "tenant").then_some(*value))
}

/// The transport `createProvider()` expects.
enum Expected {
    Api(&'static [(&'static str, &'static str)]),
    Http(&'static [(&'static str, &'static str)]),
    Smtp(fn() -> SesSmtpTransport),
}

fn smtp(region: Option<&str>, host: &str, port: i64) -> SesSmtpTransport {
    SesSmtpTransport::new(USER, PASSWORD, region, None, Some(logger()), host, port)
}

#[rstest]
#[case::api(dsn("ses+api", "default", None, None, None, &[]), true)]
#[case::https(dsn("ses+https", "default", None, None, None, &[]), true)]
#[case::ses(dsn("ses", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("ses+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("ses+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("ses+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, SesTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(
    dsn("ses+api", "default", Some(USER), Some(PASSWORD), None, &[]),
    Expected::Api(&[("region", "eu-west-1")])
)]
#[case::api_region(
    dsn("ses+api", "default", Some(USER), Some(PASSWORD), None, &[("region", "eu-west-2")]),
    Expected::Api(&[("region", "eu-west-2")])
)]
#[case::api_endpoint(
    dsn("ses+api", "example.com", Some(USER), Some(PASSWORD), Some(8080), &[]),
    Expected::Api(&[("region", "eu-west-1"), ("endpoint", "https://example.com:8080")])
)]
#[case::api_session_token(
    dsn("ses+api", "default", Some(USER), Some(PASSWORD), None, &[("session_token", "se$sion")]),
    Expected::Api(&[("region", "eu-west-1"), ("sessionToken", "se$sion")])
)]
#[case::api_region_session_token(
    dsn("ses+api", "default", Some(USER), Some(PASSWORD), None, &[("region", "eu-west-2"), ("session_token", "se$sion")]),
    Expected::Api(&[("region", "eu-west-2"), ("sessionToken", "se$sion")])
)]
#[case::api_endpoint_session_token(
    dsn("ses+api", "example.com", Some(USER), Some(PASSWORD), Some(8080), &[("session_token", "se$sion")]),
    Expected::Api(&[("region", "eu-west-1"), ("endpoint", "https://example.com:8080"), ("sessionToken", "se$sion")])
)]
#[case::api_tenant(
    dsn("ses+api", "default", Some(USER), Some(PASSWORD), None, &[("tenant", "my-tenant")]),
    Expected::Api(&[("region", "eu-west-1"), ("tenant", "my-tenant")])
)]
#[case::https(
    dsn("ses+https", "default", Some(USER), Some(PASSWORD), None, &[]),
    Expected::Http(&[("region", "eu-west-1")])
)]
#[case::ses(
    dsn("ses", "default", Some(USER), Some(PASSWORD), None, &[]),
    Expected::Http(&[("region", "eu-west-1")])
)]
#[case::https_endpoint(
    dsn("ses+https", "example.com", Some(USER), Some(PASSWORD), Some(8080), &[]),
    Expected::Http(&[("region", "eu-west-1"), ("endpoint", "https://example.com:8080")])
)]
#[case::https_region(
    dsn("ses+https", "default", Some(USER), Some(PASSWORD), None, &[("region", "eu-west-2")]),
    Expected::Http(&[("region", "eu-west-2")])
)]
#[case::https_session_token(
    dsn("ses+https", "default", Some(USER), Some(PASSWORD), None, &[("session_token", "se$sion")]),
    Expected::Http(&[("region", "eu-west-1"), ("sessionToken", "se$sion")])
)]
#[case::ses_session_token(
    dsn("ses", "default", Some(USER), Some(PASSWORD), None, &[("session_token", "se$sion")]),
    Expected::Http(&[("region", "eu-west-1"), ("sessionToken", "se$sion")])
)]
#[case::https_endpoint_session_token(
    dsn("ses+https", "example.com", Some(USER), Some(PASSWORD), Some(8080), &[("session_token", "se$sion")]),
    Expected::Http(&[("region", "eu-west-1"), ("endpoint", "https://example.com:8080"), ("sessionToken", "se$sion")])
)]
#[case::https_region_session_token(
    dsn("ses+https", "default", Some(USER), Some(PASSWORD), None, &[("region", "eu-west-2"), ("session_token", "se$sion")]),
    Expected::Http(&[("region", "eu-west-2"), ("sessionToken", "se$sion")])
)]
#[case::https_tenant(
    dsn("ses+https", "default", Some(USER), Some(PASSWORD), None, &[("tenant", "my-tenant")]),
    Expected::Http(&[("region", "eu-west-1"), ("tenant", "my-tenant")])
)]
#[case::smtp(
    dsn("ses+smtp", "default", Some(USER), Some(PASSWORD), None, &[]),
    Expected::Smtp(|| smtp(None, "default", 465))
)]
#[case::smtp_region(
    dsn("ses+smtp", "default", Some(USER), Some(PASSWORD), None, &[("region", "eu-west-1")]),
    Expected::Smtp(|| smtp(Some("eu-west-1"), "default", 465))
)]
#[case::smtps_region(
    dsn("ses+smtps", "default", Some(USER), Some(PASSWORD), None, &[("region", "eu-west-1")]),
    Expected::Smtp(|| smtp(Some("eu-west-1"), "default", 465))
)]
#[case::smtps_ping_threshold(
    dsn("ses+smtps", "default", Some(USER), Some(PASSWORD), None, &[("region", "eu-west-1"), ("ping_threshold", "10")]),
    Expected::Smtp(|| {
        let transport = smtp(Some("eu-west-1"), "default", 465);
        transport.set_ping_threshold(10);
        transport
    })
)]
#[case::smtps_tenant(
    dsn("ses+smtps", "default", Some(USER), Some(PASSWORD), None, &[("region", "eu-west-1"), ("tenant", "my-tenant")]),
    Expected::Smtp(|| smtp(Some("eu-west-1"), "default", 465).set_tenant(Some("my-tenant")))
)]
#[case::smtp_vpc(
    dsn("ses+smtp", "custom.vpc.endpoint", Some(USER), Some(PASSWORD), None, &[("region", "eu-west-1")]),
    Expected::Smtp(|| smtp(Some("eu-west-1"), "custom.vpc.endpoint", 465))
)]
#[case::smtps_vpc(
    dsn("ses+smtps", "custom.vpc.endpoint", Some(USER), Some(PASSWORD), None, &[("region", "eu-west-1")]),
    Expected::Smtp(|| smtp(Some("eu-west-1"), "custom.vpc.endpoint", 465))
)]
#[case::smtp_587_no_tls(
    dsn("ses+smtp", "default", Some(USER), Some(PASSWORD), Some(587), &[("region", "eu-west-1"), ("require_tls", "0")]),
    Expected::Smtp(|| {
        let transport = smtp(Some("eu-west-1"), "default", 587);
        transport.set_require_tls(false);
        transport
    })
)]
#[case::smtp_587(
    dsn("ses+smtp", "default", Some(USER), Some(PASSWORD), Some(587), &[("region", "eu-west-1")]),
    Expected::Smtp(|| smtp(Some("eu-west-1"), "default", 587))
)]
#[case::smtp_465_tls(
    dsn("ses+smtp", "default", Some(USER), Some(PASSWORD), Some(465), &[("region", "eu-west-1"), ("require_tls", "1")]),
    Expected::Smtp(|| {
        let transport = smtp(Some("eu-west-1"), "default", 465);
        transport.set_require_tls(true);
        transport
    })
)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    match expected {
        Expected::Api(extra) => {
            let transport = SesTransportFactoryTest
                .create::<SesApiAsyncAwsTransport>(&dsn)
                .unwrap()
                .expect("a SesApiAsyncAwsTransport");
            assert_eq!(
                SesApiAsyncAwsTransport::new(client(extra), None, Some(logger()))
                    .set_tenant(tenant(extra)),
                *transport
            );
        }
        Expected::Http(extra) => {
            let transport = SesTransportFactoryTest
                .create::<SesHttpAsyncAwsTransport>(&dsn)
                .unwrap()
                .expect("a SesHttpAsyncAwsTransport");
            assert_eq!(
                SesHttpAsyncAwsTransport::new(client(extra), None, Some(logger()))
                    .set_tenant(tenant(extra)),
                *transport
            );
        }
        Expected::Smtp(expected) => {
            let transport = SesTransportFactoryTest
                .create::<SesSmtpTransport>(&dsn)
                .unwrap()
                .expect("a SesSmtpTransport");
            assert_eq!(format!("{:?}", expected()), format!("{transport:?}"));
        }
    }
}

#[test]
fn testEmptyTenantOptionIsIgnored() {
    for scheme in ["ses+smtp", "ses+smtps"] {
        let transport = SesTransportFactoryTest
            .create::<SesSmtpTransport>(&dsn(
                scheme,
                "default",
                Some(USER),
                Some(PASSWORD),
                None,
                &[("tenant", "")],
            ))
            .unwrap()
            .expect("a SesSmtpTransport");
        let mut email = Email::new(None, None);
        transport.add_ses_headers(email.get_headers_mut()).unwrap();

        assert!(!email.get_headers().has("X-SES-TENANT"), "{scheme}");
    }

    for scheme in ["ses", "ses+api", "ses+https"] {
        let client = callback_client(move |_, _, options| {
            assert!(
                !string_of(at(options, "body")).contains("TenantName"),
                "{scheme}"
            );
            message_id_response()
        });

        SesTransportFactory::new(AbstractTransportFactory::with_client(
            None,
            Some(client),
            Some(logger()),
        ))
        .create(&dsn(
            scheme,
            "default",
            Some(USER),
            Some(PASSWORD),
            None,
            &[("tenant", "")],
        ))
        .unwrap()
        .send(&SharedMessage::new(hello_email()), None)
        .unwrap();
    }
}

#[rstest]
#[case::ses_foo(
    dsn("ses+foo", "default", Some(USER), Some(PASSWORD), None, &[]),
    "The \"ses+foo\" scheme is not supported; supported schemes for mailer \"ses\" are: \"ses\", \"ses+api\", \"ses+https\", \"ses+smtp\", \"ses+smtps\"."
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: &str) {
    let error = SesTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    assert_eq!(message, error.message());
}

#[rstest]
#[case::no_password(dsn("ses+smtp", "default", Some(USER), None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        SesTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
