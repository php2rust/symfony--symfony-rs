//! Port of `Tests/RememberMe/SignatureRememberMeHandlerTest.php`.
//!
//! Upstream: symfony/security-http Tests/RememberMe/SignatureRememberMeHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray};
use php2rs_rustfony_security_http::remember_me::{
    RememberMeDetails, RememberMeHandlerInterface, RememberMeOptions, ResponseListener,
    SignatureRememberMeHandler,
};
use rstest::{fixture, rstest};
use symfony_clock::MockClock;
use symfony_http_foundation::header_bag::{Cookies, ResponseHeaderBag};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_property_access::PropertyAccess;
use symfony_security_core::signature::SignatureHasher;
use symfony_security_core::user::in_memory_user_provider::InMemoryUserProvider;
use symfony_security_core::user::{InMemoryUser, UserRef};

use crate::common::{kernel, remember_me_cookie};

/// `setUp()`.
struct Setup {
    request_stack: RequestStack,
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
        request_stack.clone(),
        RememberMeOptions::default(),
        None,
    );
    Setup {
        request_stack,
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
    let _clock = php2rs_compatibility_tools::value::clock::mock(
        php2rs_compatibility_tools::value::clock::time(),
    );

    let user = wouter();
    let expire = php2rs_compatibility_tools::value::clock::time() + 31_536_000;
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
    let expire = php2rs_compatibility_tools::value::clock::time() + 3600;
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
            php2rs_compatibility_tools::value::clock::time() + 600,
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

#[rstest]
fn testClearRememberMeCookieKeepsTheCookiesOfOtherHandlers(setup: Setup) {
    SignatureRememberMeHandler::new(
        setup.signature_hasher.clone(),
        setup.user_provider.clone(),
        setup.request_stack.clone(),
        RememberMeOptions {
            name: "OTHER_REMEMBERME".to_owned(),
            ..RememberMeOptions::default()
        },
        None,
    )
    .clear_remember_me_cookie()
    .unwrap();
    setup.handler.clear_remember_me_cookie().unwrap();

    let response = Handle::new(Response::default());
    ResponseListener
        .on_kernel_response(&ResponseEvent::new(
            kernel(),
            setup.request,
            <dyn HttpKernelInterface>::MAIN_REQUEST,
            response.clone(),
            None,
        ))
        .unwrap();

    let cookies = response.with(|r| r.headers().get_cookies(ResponseHeaderBag::COOKIES_FLAT));
    let Ok(Cookies::Flat(cookies)) = cookies else {
        panic!("flat cookies");
    };
    let cookies: Vec<_> = cookies
        .iter()
        .map(|cookie| (cookie.name().to_string_lossy(), cookie.value()))
        .collect();
    assert_eq!(
        vec![
            ("OTHER_REMEMBERME".into(), None),
            ("REMEMBERME".into(), None)
        ],
        cookies
    );
}

#[rstest]
fn testRememberMeCookieExpiresWithTheClock(setup: Setup) {
    let clock = Arc::new(MockClock::new("2020-01-01 00:00:00 UTC", None).unwrap());
    let signature_hasher = SignatureHasher::new(
        Arc::new(PropertyAccess::create_property_accessor()),
        Vec::new(),
        b"s3cret",
        None,
        None,
    )
    .unwrap()
    .with_clock(clock.clone());
    let handler = SignatureRememberMeHandler::new(
        Arc::new(signature_hasher),
        setup.user_provider.clone(),
        setup.request_stack.clone(),
        RememberMeOptions {
            lifetime: 3600,
            ..RememberMeOptions::default()
        },
        None,
    )
    .with_clock(clock.clone());
    setup.user_provider.create_user(&wouter()).unwrap();

    handler.create_remember_me_cookie(&wouter()).unwrap();

    let cookie = remember_me_cookie(&setup.request).expect("the cookie attribute");
    // 2020-01-01 01:00:00 UTC
    assert_eq!(1_577_840_400, cookie.expires_time());

    let remember_me_details =
        RememberMeDetails::from_raw_cookie(&cookie.value().unwrap().to_string_lossy()).unwrap();
    handler
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap();

    clock.sleep(3601).unwrap();

    let e = handler
        .consume_remember_me_cookie(&remember_me_details)
        .unwrap_err();
    assert!(e.is_a("AuthenticationException"));
    assert_eq!("The cookie has expired.", e.message);
}
