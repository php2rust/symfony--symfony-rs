//! Port of `Tests/Security/TestBrowserAccessTokenAuthenticatorTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Security/TestBrowserAccessTokenAuthenticatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::security::test_browser_access_token_authenticator::TestBrowserAccessTokenAuthenticator;
use symfony_framework_bundle::test::TestBrowserToken;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_security_core::Error;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::token_interface::token_value;
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::access_token::{
    AccessTokenHandlerInterface, HeaderAccessTokenExtractor,
};
use symfony_security_http::authentication::AuthenticatorInterface as _;
use symfony_security_http::authenticator::AccessTokenAuthenticator;
use symfony_security_http::authenticator::access_token_authenticator::SCOPE_ATTRIBUTE;
use symfony_security_http::authenticator::passport::badge::UserBadge;

/// `$this->createStub(AccessTokenHandlerInterface::class)`.
struct StubHandler;

impl AccessTokenHandlerInterface for StubHandler {
    fn get_user_badge_from(&self, _: &str) -> Result<UserBadge, Error> {
        unreachable!("no request has an access token")
    }
}

fn authenticator() -> TestBrowserAccessTokenAuthenticator {
    TestBrowserAccessTokenAuthenticator::new(
        Arc::new(AccessTokenAuthenticator::new(
            Arc::new(StubHandler),
            Arc::new(HeaderAccessTokenExtractor::default()),
            None,
            None,
            None,
            None,
        )),
        "api",
        None,
    )
}

fn user() -> UserRef {
    Arc::new(InMemoryUser::new(Some("dunglas"), None, vec!["ROLE_USER".to_owned()], true).unwrap())
}

/// A request with the token of the test client for `firewall`.
fn request(firewall: &str, token: &TokenRef) -> RequestHandle {
    let mut request = Request::create("/").unwrap();
    let mut tokens = PhpArray::new();
    tokens.insert(firewall, token_value(token));
    request
        .attributes_mut()
        .set("_security_test_tokens", Value::Array(tokens));
    Handle::new(request)
}

#[test]
fn testAuthenticatesTheUserOfTheTestClientOnAFirewallWithoutUserProvider() {
    let user = user();
    let token = TestBrowserToken::new(user.get_roles(), Some(Arc::clone(&user)), "api").into_ref();
    token.set_attributes(php_array!["foo" => "bar"]).unwrap();
    let request = request("api", &token);

    let authenticator = authenticator();

    assert_eq!(None, authenticator.supports(&request).unwrap());

    let mut passport = authenticator.authenticate(&request).unwrap();

    assert!(Arc::ptr_eq(&user, &passport.get_user().unwrap()));

    let authenticated_token = authenticator.create_token(&mut passport, "api").unwrap();

    assert!(Arc::ptr_eq(&user, &authenticated_token.get_user().unwrap()));
    assert_eq!(
        vec!["ROLE_USER".to_owned()],
        authenticated_token.get_role_names()
    );
    let mut expected = php_array!["foo" => "bar"];
    expected.insert(SCOPE_ATTRIBUTE, Value::Array(PhpArray::new()));
    assert!(Value::Array(expected).identical(&Value::Array(authenticated_token.get_attributes())));
}

#[test]
fn testIgnoresTheUserOfTheTestClientOnAnotherFirewall() {
    let user = user();
    let token = TestBrowserToken::new(user.get_roles(), Some(user), "main").into_ref();

    assert_eq!(
        Some(false),
        authenticator().supports(&request("main", &token)).unwrap()
    );
}
