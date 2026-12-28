//! Port of Symfony\Component\Mailer\Bridge\Postmark\Tests\Transport\PostmarkTransportFactoryTest.php.
//!
//! Upstream: symfony/postmark-mailer Tests/Transport/PostmarkTransportFactoryTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_postmark_mailer::transport::{
    PostmarkApiTransport, PostmarkSmtpTransport, PostmarkTransportFactory,
};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_mailer::test::api::mock_client;
use symfony_mailer::test::{AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, USER, dsn};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct PostmarkTransportFactoryTest;

impl AbstractTransportFactoryTestCase for PostmarkTransportFactoryTest {
    /// `new PostmarkTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(PostmarkTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(mock_client()),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

/// The transports `createProvider()` expects: the API transport's host,
/// port and message stream, or the SMTP transport's message stream.
enum Expected {
    Api(Option<&'static str>, Option<i64>, Option<&'static str>),
    Smtp(Option<&'static str>),
}

#[rstest]
#[case::api(dsn("postmark+api", "default", None, None, None, &[]), true)]
#[case::postmark(dsn("postmark", "default", None, None, None, &[]), true)]
#[case::smtp(dsn("postmark+smtp", "default", None, None, None, &[]), true)]
#[case::smtps(dsn("postmark+smtps", "default", None, None, None, &[]), true)]
#[case::smtp_host(dsn("postmark+smtp", "example.com", None, None, None, &[]), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, PostmarkTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api(dsn("postmark+api", "default", Some(USER), None, None, &[]), Expected::Api(None, None, None))]
#[case::api_host_port(
    dsn("postmark+api", "example.com", Some(USER), Some(""), Some(8080), &[]),
    Expected::Api(Some("example.com"), Some(8080), None)
)]
#[case::api_message_stream(
    dsn("postmark+api", "example.com", Some(USER), Some(""), Some(8080), &[("message_stream", "broadcasts")]),
    Expected::Api(Some("example.com"), Some(8080), Some("broadcasts"))
)]
#[case::postmark(dsn("postmark", "default", Some(USER), None, None, &[]), Expected::Smtp(None))]
#[case::smtp(dsn("postmark+smtp", "default", Some(USER), None, None, &[]), Expected::Smtp(None))]
#[case::smtps(dsn("postmark+smtps", "default", Some(USER), None, None, &[]), Expected::Smtp(None))]
#[case::smtps_message_stream(
    dsn("postmark+smtps", "default", Some(USER), None, None, &[("message_stream", "broadcasts")]),
    Expected::Smtp(Some("broadcasts"))
)]
fn testCreate(#[case] dsn: Dsn, #[case] expected: Expected) {
    let test = PostmarkTransportFactoryTest;
    match expected {
        Expected::Api(host, port, message_stream) => {
            let transport = test
                .create::<PostmarkApiTransport>(&dsn)
                .expect("a transport")
                .expect("a PostmarkApiTransport");
            let mut expected = PostmarkApiTransport::new(
                USER,
                Some(mock_client()),
                None,
                Some(Arc::new(NullLogger)),
            )
            .expect("transport")
            .set_host(host)
            .set_port(port);
            if let Some(message_stream) = message_stream {
                expected = expected.set_message_stream(message_stream);
            }
            assert_eq!(expected, *transport);
        }
        Expected::Smtp(message_stream) => {
            let transport = test
                .create::<PostmarkSmtpTransport>(&dsn)
                .expect("a transport")
                .expect("a PostmarkSmtpTransport");
            let mut expected = PostmarkSmtpTransport::new(USER, None, Some(Arc::new(NullLogger)));
            if let Some(message_stream) = message_stream {
                expected = expected.set_message_stream(message_stream);
            }
            assert_eq!(expected, *transport);
        }
    }
}

#[rstest]
#[case::foo(
    dsn("postmark+foo", "default", Some(USER), None, None, &[]),
    Some("The \"postmark+foo\" scheme is not supported; supported schemes for mailer \"postmark\" are: \"postmark\", \"postmark+api\", \"postmark+smtp\", \"postmark+smtps\".")
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = PostmarkTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::api(dsn("postmark+api", "default", None, None, None, &[]))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        PostmarkTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}

#[rstest]
#[case::postmark("postmark")]
#[case::smtp("postmark+smtp")]
#[case::smtps("postmark+smtps")]
fn testSmtpTransportRequiresTls(#[case] scheme: &str) {
    let transport = PostmarkTransportFactoryTest
        .create::<PostmarkSmtpTransport>(&dsn(scheme, "default", Some(USER), None, None, &[]))
        .expect("a transport")
        .expect("a PostmarkSmtpTransport");
    assert!(transport.is_tls_required());

    let transport: Arc<dyn Any + Send + Sync> = PostmarkTransportFactoryTest
        .get_factory()
        .create(&dsn(
            "postmark+smtp",
            "default",
            Some(USER),
            None,
            None,
            &[("require_tls", "false")],
        ))
        .expect("a transport");
    let Ok(transport) = transport.downcast::<PostmarkSmtpTransport>() else {
        panic!("a PostmarkSmtpTransport");
    };
    assert!(!transport.is_tls_required());
}
