//! Port of `Tests/RememberMe/SignatureRememberMeHandlerTest.php`.
//!
//! Upstream: symfony/security-http Tests/RememberMe/SignatureRememberMeHandlerTest.php

use std::sync::Arc;

use php_value::{Handle, PhpArray};
use rstest::{fixture, rstest};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_property_access::PropertyAccess;
use symfony_security_core::signature::SignatureHasher;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::remember_me::{
    RememberMeDetails, RememberMeHandlerInterface, RememberMeOptions, SignatureRememberMeHandler,
};

use crate::common::remember_me_cookie;

/// `setUp()`.
struct Setup {
    signature_hasher: Arc<SignatureHasher>,
    user_provider: Arc<InMemoryUserProvider>,
    request: RequestHandle,
    handler: SignatureRememberMeHandler,
}

#[fixture]
fn setup() -> Setup {
    let signature_hasher = Arc::new(
        SignatureHasher::new(
            Arc::new(PropertyAccess::create_property_accessor()),
            Vec::new(),
            b"s3cret",
            None,
            None,
        )
        .unwrap(),
    );
    let user_provider = Arc::new(InMemoryUserProvider::new(&PhpArray::new()).unwrap());
    let request_stack = RequestStack::new([]);
    let request = Handle::new(Request::create("/login").unwrap());
    request_stack.push(request.clone());
    let handler = SignatureRememberMeHandler::new(
        signature_hasher.clone(),
        user_provider.clone(),
        request_stack,
        RememberMeOptions::default(),
        None,
    );
    Setup {
        signature_hasher,
        user_provider,
        request,
        handler,
    }
}

fn wouter() -> UserRef {
    Arc::new(InMemoryUser::new(Some("wouter"), None, Vec::new(), true).unwrap())
}

#[rstest]
fn testCreateRememberMeCookie(setup: Setup) {
    // #[Group('time-sensitive')]
    let _clock = php_value::clock::mock(php_value::clock::time());

    let user = wouter();
    let expire = php_value::clock::time() + 31_536_000;
    let signature = setup
        .signature_hasher
        .compute_signature_hash(&user, expire)
        .unwrap();
    setup.user_provider.create_user(&wouter()).unwrap();

    setup.handler.create_remember_me_cookie(&user).unwrap();

    let cookie = remember_me_cookie(&setup.request).expect("the cookie attribute");
    assert_eq!(
        format!(":d291dGVy:{expire}:{signature}"),
        cookie.value().unwrap().to_string_lossy()
    );
}

#[rstest]
fn testClearRememberMeCookie(setup: Setup) {
    setup.handler.clear_remember_me_cookie().unwrap();

    let cookie = remember_me_cookie(&setup.request).expect("the cookie attribute");
    assert_eq!(None, cookie.value());
}

#[rstest]
fn testConsumeRememberMeCookieValid(setup: Setup) {
    let user = wouter();
    let expire = php_value::clock::time() + 3600;
    let signature = setup
        .signature_hasher
        .compute_signature_hash(&user, expire)
        .unwrap();
    setup.user_provider.create_user(&wouter()).unwrap();

    let remember_me_details = RememberMeDetails::new("wouter", expire, &signature);
    setup
        .handler
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap();

    let cookie = remember_me_cookie(&setup.request).expect("the cookie attribute");
    assert_ne!(
        RememberMeDetails::new("wouter", expire, &signature).to_string(),
        cookie.value().unwrap().to_string_lossy()
    );
}

#[rstest]
fn testConsumeRememberMeCookieInvalidHash(setup: Setup) {
    let e = setup
        .handler
        .consume_remember_me_cookie(&RememberMeDetails::new(
            "wouter",
            php_value::clock::time() + 600,
            "badsignature",
        ))
        .unwrap_err();

    assert!(e.is_a("AuthenticationException"));
    assert_eq!("The cookie's hash is invalid.", e.message);
}

#[rstest]
fn testConsumeRememberMeCookieExpired(setup: Setup) {
    let user = wouter();
    let signature = setup
        .signature_hasher
        .compute_signature_hash(&user, 360)
        .unwrap();

    let e = setup
        .handler
        .consume_remember_me_cookie(&RememberMeDetails::new("wouter", 360, &signature))
        .unwrap_err();

    assert!(e.is_a("AuthenticationException"));
    assert_eq!("The cookie has expired.", e.message);
}
