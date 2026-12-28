//! Port of `Tests/Authenticator/AccessToken/HeaderAccessTokenAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/AccessToken/HeaderAccessTokenAuthenticatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, php_array};
use php2rs_rustfony_security_http::access_token::HeaderAccessTokenExtractor;
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::AccessTokenAuthenticator;
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;

use crate::common::security_error;
use crate::fixtures::InMemoryAccessTokenHandler;

/// `setUp()`.
struct Setup {
    user_provider: Arc<InMemoryUserProvider>,
    access_token_handler: Arc<InMemoryAccessTokenHandler>,
}

#[fixture]
fn setup() -> Setup {
    Setup {
        user_provider: Arc::new(InMemoryUserProvider::default()),
        access_token_handler: Arc::new(InMemoryAccessTokenHandler::default()),
    }
}

impl Setup {
    /// `setUpAuthenticator($headerParameter, $tokenType)`.
    fn authenticator(&self, header_parameter: &str, token_type: &str) -> AccessTokenAuthenticator {
        AccessTokenAuthenticator::new(
            self.access_token_handler.clone(),
            Arc::new(HeaderAccessTokenExtractor::new(
                header_parameter,
                token_type,
            )),
            Some(self.user_provider.clone()),
            None,
            None,
            None,
        )
    }
}

/// `new Request([], [], [], [], [], $server)`.
pub fn server_request(server: PhpArray) -> RequestHandle {
    Handle::new(
        Request::new(Parameters {
            server,
            ..Default::default()
        })
        .unwrap(),
    )
}

fn authorization(value: &str) -> RequestHandle {
    server_request(php_array!["HTTP_AUTHORIZATION" => value])
}

#[rstest]
#[case::valid("Bearer VALID_ACCESS_TOKEN")]
#[case::invalid("Bearer INVALID_ACCESS_TOKEN")]
fn testSupport(setup: Setup, #[case] header: &str) {
    let authenticator = setup.authenticator("Authorization", "Bearer");

    assert_eq!(
        None,
        authenticator.supports(&authorization(header)).unwrap()
    );
}

#[rstest]
#[case::valid("JWT VALID_ACCESS_TOKEN", None)]
#[case::invalid("JWT INVALID_ACCESS_TOKEN", None)]
#[case::bearer_valid("Bearer VALID_ACCESS_TOKEN", Some(false))]
#[case::bearer_invalid("Bearer INVALID_ACCESS_TOKEN", Some(false))]
fn testSupportsWithCustomTokenType(
    setup: Setup,
    #[case] header: &str,
    #[case] result: Option<bool>,
) {
    let authenticator = setup.authenticator("Authorization", "JWT");

    assert_eq!(
        result,
        authenticator.supports(&authorization(header)).unwrap()
    );
}

#[rstest]
#[case::valid("HTTP_X_FOO", "Bearer VALID_ACCESS_TOKEN", None)]
#[case::invalid("HTTP_X_FOO", "Bearer INVALID_ACCESS_TOKEN", None)]
#[case::authorization_valid("HTTP_AUTHORIZATION", "Bearer VALID_ACCESS_TOKEN", Some(false))]
#[case::authorization_invalid("HTTP_AUTHORIZATION", "Bearer INVALID_ACCESS_TOKEN", Some(false))]
fn testSupportsWithCustomHeaderParameter(
    setup: Setup,
    #[case] name: &str,
    #[case] header: &str,
    #[case] result: Option<bool>,
) {
    let authenticator = setup.authenticator("X-FOO", "Bearer");

    let request = server_request(php_array![name => header]);
    assert_eq!(result, authenticator.supports(&request).unwrap());
}

#[rstest]
fn testAuthenticate(setup: Setup) {
    setup.access_token_handler.add("VALID_ACCESS_TOKEN", "foo");
    let authenticator = setup.authenticator("Authorization", "Bearer");

    let request = authorization("Bearer VALID_ACCESS_TOKEN");
    let passport = authenticator.authenticate(&request).unwrap();
    assert!(passport.is_self_validating());
}

#[rstest]
fn testAuthenticateWithCustomTokenType(setup: Setup) {
    setup.access_token_handler.add("VALID_ACCESS_TOKEN", "foo");
    let authenticator = setup.authenticator("Authorization", "JWT");

    let request = authorization("JWT VALID_ACCESS_TOKEN");
    let passport = authenticator.authenticate(&request).unwrap();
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
    let authenticator = setup.authenticator("Authorization", "Bearer");

    let request = header.map_or_else(|| server_request(PhpArray::new()), authorization);
    let Err(e) = authenticator.authenticate(&request) else {
        panic!("a BadCredentialsException");
    };
    let e = security_error(&e);
    assert!(e.is_a("BadCredentialsException"));
    assert_eq!(error_message, e.message);
}
