//! Port of Symfony\Component\Mailer\Bridge\Postal\Tests\Transport\PostalTransportFactoryTest.php.
//!
//! Upstream: symfony/postal-mailer Tests/Transport/PostalTransportFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_postal_mailer::transport::{PostalApiTransport, PostalTransportFactory};
use psr_log::NullLogger;
use rstest::rstest;
use symfony_http_client::MockHttpClient;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_mailer::test::{
    AbstractTransportFactoryTestCase, IncompleteDsnTestTrait, PASSWORD, USER,
};
use symfony_mailer::transport::{AbstractTransportFactory, Dsn, TransportFactoryInterface};

struct PostalTransportFactoryTest;

impl AbstractTransportFactoryTestCase for PostalTransportFactoryTest {
    /// `new PostalTransportFactory(null, new MockHttpClient(), new NullLogger())`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface> {
        Box::new(PostalTransportFactory::new(
            AbstractTransportFactory::with_client(
                None,
                Some(Arc::new(MockHttpClient::new(ResponseFactory::None, None))),
                Some(Arc::new(NullLogger)),
            ),
        ))
    }
}

fn dsn(scheme: &str, host: &str, user: Option<&str>, password: Option<&str>) -> Dsn {
    Dsn::new(
        scheme,
        host,
        user.map(str::to_owned),
        password.map(str::to_owned),
        None,
        PhpArray::new(),
    )
}

/// `new PostalApiTransport($token, 'postal.localhost', new MockHttpClient(), null, $logger)`.
fn api_transport(token: &str) -> PostalApiTransport {
    PostalApiTransport::new(
        token,
        "postal.localhost",
        Some(Arc::new(MockHttpClient::new(ResponseFactory::None, None))),
        None,
        Some(Arc::new(NullLogger)),
    )
    .expect("transport")
}

#[rstest]
#[case::postal_api(dsn("postal+api", "postal.localhost", None, None), true)]
#[case::postal(dsn("postal", "postal.localhost", None, None), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, PostalTransportFactoryTest.supports(&dsn));
}

#[rstest]
#[case::api_password(dsn("postal+api", "postal.localhost", None, Some(PASSWORD)), PASSWORD)]
#[case::password(dsn("postal", "postal.localhost", None, Some(PASSWORD)), PASSWORD)]
#[case::api_user(dsn("postal+api", "postal.localhost", Some(USER), None), USER)]
#[case::user(dsn("postal", "postal.localhost", Some(USER), None), USER)]
fn testCreate(#[case] dsn: Dsn, #[case] token: &str) {
    let transport = PostalTransportFactoryTest
        .create::<PostalApiTransport>(&dsn)
        .expect("a transport")
        .expect("a PostalApiTransport");
    assert_eq!(api_transport(token), *transport);
}

#[rstest]
#[case::postal_foo(
    dsn("postal+foo", "postal.localhost", None, Some(PASSWORD)),
    Some(
        "The \"postal+foo\" scheme is not supported; supported schemes for mailer \"postal\" are: \"postal\", \"postal+api\"."
    )
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: Option<&str>) {
    let error = PostalTransportFactoryTest
        .unsupported_scheme_exception(&dsn)
        .expect("an UnsupportedSchemeException");
    if let Some(message) = message {
        assert_eq!(message, error.message());
    }
}

#[rstest]
#[case::no_token(dsn("postal+api", "postal.localhost", None, None))]
fn testIncompleteDsnException(#[case] dsn: Dsn) {
    assert!(
        PostalTransportFactoryTest
            .incomplete_dsn_exception(&dsn)
            .is_some()
    );
}
