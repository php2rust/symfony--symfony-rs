//! Port of `Tests/Authenticator/AccessToken/FormEncodedBodyAccessTokenAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-http Tests/Authenticator/AccessToken/FormEncodedBodyAccessTokenAuthenticatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_security_http::access_token::FormEncodedBodyExtractor;
use php2rs_rustfony_security_http::authentication::AuthenticatorInterface;
use php2rs_rustfony_security_http::authenticator::AccessTokenAuthenticator;
use rstest::{fixture, rstest};
use symfony_http_foundation::request::{Content, Parameters, Request};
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
    /// `setUpAuthenticator($parameter)`.
    fn authenticator(&self, parameter: &str) -> AccessTokenAuthenticator {
        AccessTokenAuthenticator::new(
            self.access_token_handler.clone(),
            Arc::new(FormEncodedBodyExtractor::new(parameter)),
            Some(self.user_provider.clone()),
            None,
            None,
            None,
        )
    }
}

/// `new Request([], [], [], [], [], $server, $content)`, then
/// `$request->request->set(...)` for each body parameter and
/// `$request->setMethod($method)`.
fn request(
    server: PhpArray,
    content: Option<&str>,
    body: &[(&str, &str)],
    method: &str,
) -> RequestHandle {
    let mut request = Request::new(Parameters {
        server,
        content: content.map_or(Content::Null, |c| Content::String(PhpString::from(c))),
        ..Default::default()
    })
    .unwrap();
    for (name, value) in body {
        request
            .request_mut()
            .set(name, Value::from(*value))
            .unwrap();
    }
    request.set_method(method);
    Handle::new(request)
}

fn form() -> PhpArray {
    php_array!["CONTENT_TYPE" => "application/x-www-form-urlencoded"]
}

#[rstest]
fn testSupport(setup: Setup) {
    let authenticator = setup.authenticator("access_token");
    let request = request(
        form(),
        None,
        &[("access_token", "INVALID_ACCESS_TOKEN")],
        "POST",
    );

    assert_eq!(None, authenticator.supports(&request).unwrap());
}

#[rstest]
fn testSupportsWithCustomParameter(setup: Setup) {
    let authenticator = setup.authenticator("protection-token");
    let request = request(
        form(),
        None,
        &[("protection-token", "INVALID_ACCESS_TOKEN")],
        "POST",
    );

    assert_eq!(None, authenticator.supports(&request).unwrap());
}

#[rstest]
fn testAuthenticate(setup: Setup) {
    setup.access_token_handler.add("VALID_ACCESS_TOKEN", "foo");
    let authenticator = setup.authenticator("access_token");

    let request = request(
        form(),
        Some("access_token=VALID_ACCESS_TOKEN"),
        &[("access_token", "VALID_ACCESS_TOKEN")],
        "POST",
    );
    let passport = authenticator.authenticate(&request).unwrap();
    assert!(passport.is_self_validating());
}

#[rstest]
fn testAuthenticateWithCustomParameter(setup: Setup) {
    setup.access_token_handler.add("VALID_ACCESS_TOKEN", "foo");
    let authenticator = setup.authenticator("protection-token");

    let request = request(
        form(),
        None,
        &[("protection-token", "VALID_ACCESS_TOKEN")],
        "POST",
    );
    let passport = authenticator.authenticate(&request).unwrap();
    assert!(passport.is_self_validating());
}

/// `provideInvalidAuthenticateData()`.
fn invalid_request(case: &str) -> RequestHandle {
    match case {
        "get" => request(PhpArray::new(), None, &[], "GET"),
        "post" => request(PhpArray::new(), None, &[], "POST"),
        "header" => request(
            php_array!["HTTP_AUTHORIZATION" => "Bearer VALID_ACCESS_TOKEN"],
            None,
            &[],
            "POST",
        ),
        "other_parameter" => request(
            PhpArray::new(),
            None,
            &[("foo", "VALID_ACCESS_TOKEN")],
            "POST",
        ),
        _ => request(
            form(),
            None,
            &[("access_token", "INVALID_ACCESS_TOKEN")],
            "POST",
        ),
    }
}

#[rstest]
#[case::get("get", "Invalid credentials.")]
#[case::post("post", "Invalid credentials.")]
#[case::header("header", "Invalid credentials.")]
#[case::other_parameter("other_parameter", "Invalid credentials.")]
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
