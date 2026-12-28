//! Port of `Tests/Authenticator/AccessToken/ChainedAccessTokenExtractorsTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/AccessToken/ChainedAccessTokenExtractorsTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_security_http::access_token::{
    ChainAccessTokenExtractor, FormEncodedBodyExtractor, HeaderAccessTokenExtractor,
    QueryAccessTokenExtractor,
};
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::AccessTokenAuthenticator;
use rstest::{fixture, rstest};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;

use crate::common::security_error;
use crate::fixtures::InMemoryAccessTokenHandler;
use crate::header_access_token_authenticator_test::server_request;

/// `setUp()`.
struct Setup {
    access_token_handler: Arc<InMemoryAccessTokenHandler>,
    authenticator: AccessTokenAuthenticator,
}

/// `setUp()` and `setUpAuthenticator()`.
#[fixture]
fn setup() -> Setup {
    let access_token_handler = Arc::new(InMemoryAccessTokenHandler::default());
    let authenticator = AccessTokenAuthenticator::new(
        access_token_handler.clone(),
        Arc::new(ChainAccessTokenExtractor::new(vec![
            Arc::new(FormEncodedBodyExtractor::default()),
            Arc::new(QueryAccessTokenExtractor::default()),
            Arc::new(HeaderAccessTokenExtractor::default()),
        ])),
        Some(Arc::new(InMemoryUserProvider::default())),
        None,
        None,
        None,
    );
    Setup {
        access_token_handler,
        authenticator,
    }
}

fn authorization(value: &str) -> RequestHandle {
    server_request(php_array!["HTTP_AUTHORIZATION" => value])
}

#[rstest]
#[case::valid("Bearer VALID_ACCESS_TOKEN")]
#[case::invalid("Bearer INVALID_ACCESS_TOKEN")]
fn testSupport(setup: Setup, #[case] header: &str) {
    assert_eq!(
        None,
        setup
            .authenticator
            .supports(&authorization(header))
            .unwrap()
    );
}

#[rstest]
fn testAuthenticate(setup: Setup) {
    setup.access_token_handler.add("VALID_ACCESS_TOKEN", "foo");

    let request = authorization("Bearer VALID_ACCESS_TOKEN");
    let passport = setup.authenticator.authenticate(&request).unwrap();
    assert!(passport.is_self_validating());
}

#[rstest]
#[case::no_header(None, "Invalid credentials.")]
#[case::bad(Some("BAD"), "Invalid credentials.")]
#[case::other_type(Some("JWT FOO"), "Invalid credentials.")]
#[case::whitespaces(
    Some("Bearer contains invalid characters such as whitespaces"),
    "Invalid credentials."
)]
#[case::no_space(Some("BearerVALID_ACCESS_TOKEN"), "Invalid credentials.")]
#[case::unknown_token(
    Some("Bearer INVALID_ACCESS_TOKEN"),
    "Invalid access token or invalid user."
)]
fn testAuthenticateInvalid(
    setup: Setup,
    #[case] header: Option<&str>,
    #[case] error_message: &str,
) {
    let request = header.map_or_else(|| server_request(PhpArray::new()), authorization);
    let Err(e) = setup.authenticator.authenticate(&request) else {
        panic!("a BadCredentialsException");
    };
    let e = security_error(&e);
    assert!(e.is_a("BadCredentialsException"));
    assert_eq!(error_message, e.message);
}
