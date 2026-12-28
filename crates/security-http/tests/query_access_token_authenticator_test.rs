//! Port of `Tests/Authenticator/AccessToken/QueryAccessTokenAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/AccessToken/QueryAccessTokenAuthenticatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::QueryAccessTokenExtractor;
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
    /// `setUpAuthenticator($parameter)`.
    fn authenticator(&self, parameter: &str) -> AccessTokenAuthenticator {
        AccessTokenAuthenticator::new(
            self.access_token_handler.clone(),
            Arc::new(QueryAccessTokenExtractor::new(parameter)),
            Some(self.user_provider.clone()),
            None,
            None,
            None,
        )
    }
}

/// `new Request()` with `$request->query->set($name, $value)`.
fn query_request(name: &str, value: Value) -> RequestHandle {
    let request = server_request(PhpArray::new());
    request.with_mut(|r| r.query_mut().set(name, value).unwrap());
    request
}

#[rstest]
fn testSupport(setup: Setup) {
    let authenticator = setup.authenticator("access_token");
    let request = query_request("access_token", Value::from("INVALID_ACCESS_TOKEN"));

    assert_eq!(None, authenticator.supports(&request).unwrap());
}

#[rstest]
fn testSupportsWithCustomParameter(setup: Setup) {
    let authenticator = setup.authenticator("protection-token");
    let request = query_request("protection-token", Value::from("INVALID_ACCESS_TOKEN"));

    assert_eq!(None, authenticator.supports(&request).unwrap());
}

#[rstest]
fn testAuthenticate(setup: Setup) {
    setup.access_token_handler.add("VALID_ACCESS_TOKEN", "foo");
    let authenticator = setup.authenticator("access_token");

    let request = query_request("access_token", Value::from("VALID_ACCESS_TOKEN"));
    let passport = authenticator.authenticate(&request).unwrap();
    assert!(passport.is_self_validating());
}

#[rstest]
fn testAuthenticateWithCustomParameter(setup: Setup) {
    setup.access_token_handler.add("VALID_ACCESS_TOKEN", "foo");
    let authenticator = setup.authenticator("protection-token");

    let request = query_request("protection-token", Value::from("VALID_ACCESS_TOKEN"));
    let passport = authenticator.authenticate(&request).unwrap();
    assert!(passport.is_self_validating());
}

/// `provideInvalidAuthenticateData()`.
fn invalid_request(case: &str) -> RequestHandle {
    match case {
        "empty" => server_request(PhpArray::new()),
        "header" => server_request(php_array!["HTTP_AUTHORIZATION" => "Bearer VALID_ACCESS_TOKEN"]),
        "other_parameter" => query_request("foo", Value::from("VALID_ACCESS_TOKEN")),
        "integer" => query_request("access_token", Value::Int(123_456_789)),
        _ => query_request("access_token", Value::from("INVALID_ACCESS_TOKEN")),
    }
}

#[rstest]
#[case::empty("empty", "Invalid credentials.")]
#[case::header("header", "Invalid credentials.")]
#[case::other_parameter("other_parameter", "Invalid credentials.")]
#[case::integer("integer", "Invalid credentials.")]
#[case::unknown_token("unknown_token", "Invalid access token or invalid user.")]
fn testAuthenticateInvalid(setup: Setup, #[case] case: &str, #[case] error_message: &str) {
    let authenticator = setup.authenticator("access_token");

    let Err(e) = authenticator.authenticate(&invalid_request(case)) else {
        panic!("a BadCredentialsException");
    };
    let e = security_error(&e);
    assert!(e.is_a("BadCredentialsException"));
    assert_eq!(error_message, e.message);
}
