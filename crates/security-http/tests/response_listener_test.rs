//! Port of `Tests/RememberMe/ResponseListenerTest.php`. The mocked header
//! bag's `setCookie()` expectations become the response's cookies.
//!
//! Upstream: symfony/security-http Tests/RememberMe/ResponseListenerTest.php

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_security_http::remember_me::ResponseListener;
use php2rs_rustfony_security_http::remember_me::response_listener::{
    COOKIE_ATTR_NAME, COOKIES_ATTR_NAME,
};
use symfony_event_dispatcher::Subscription;
use symfony_http_foundation::cookie::{Cookie, Options};
use symfony_http_foundation::cookie_object::CookieObject;
use symfony_http_foundation::header_bag::{Cookies, ResponseHeaderBag};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};

use crate::common::{kernel, request};

/// `new Cookie('rememberme', null, 0, '/', null, false, true, false, null)`.
fn remember_me_cookie() -> Cookie {
    cookie("rememberme")
}

fn cookie(name: &str) -> Cookie {
    Cookie::new(
        name,
        Options {
            value: None,
            expire: 0.into(),
            path: Some("/".into()),
            domain: None,
            secure: Some(false),
            http_only: true,
            raw: false,
            same_site: None,
            partitioned: false,
        },
    )
    .unwrap()
}

/// `getRequest($attributes)`.
fn get_request(cookie: Option<Cookie>) -> RequestHandle {
    let request = request();
    if let Some(cookie) = cookie {
        request.with_mut(|r| {
            r.attributes_mut()
                .set(COOKIE_ATTR_NAME, CookieObject::value(cookie));
        });
    }
    request
}

/// `getEvent($request, $response, $type)`.
fn get_event(request: RequestHandle, response: ResponseHandle, request_type: i64) -> ResponseEvent {
    ResponseEvent::new(kernel(), request, request_type, response, None)
}

/// The cookies `setCookie()` got.
fn set_cookies(response: &ResponseHandle) -> Vec<Cookie> {
    let cookies = response.with(|r| r.headers().get_cookies(ResponseHeaderBag::COOKIES_FLAT));
    let Ok(Cookies::Flat(cookies)) = cookies else {
        panic!("flat cookies");
    };
    cookies
}

#[test]
fn testRememberMeCookieIsSentWithResponse() {
    let cookie = remember_me_cookie();

    let request = get_request(Some(cookie.clone()));

    let response = Handle::new(Response::default());

    let listener = ResponseListener;
    listener
        .on_kernel_response(&get_event(
            request,
            response.clone(),
            <dyn HttpKernelInterface>::MAIN_REQUEST,
        ))
        .unwrap();

    assert_eq!(vec![cookie], set_cookies(&response));
}

#[test]
fn testRememberMeCookieIsNotSendWithResponseForSubRequests() {
    let request = get_request(Some(remember_me_cookie()));

    let response = Handle::new(Response::default());

    let listener = ResponseListener;
    listener
        .on_kernel_response(&get_event(
            request,
            response.clone(),
            <dyn HttpKernelInterface>::SUB_REQUEST,
        ))
        .unwrap();

    assert_eq!(0, set_cookies(&response).len());
}

#[test]
fn testRememberMeCookieIsNotSendWithResponse() {
    let request = get_request(None);

    let response = Handle::new(Response::default());

    let listener = ResponseListener;
    listener
        .on_kernel_response(&get_event(
            request,
            response.clone(),
            <dyn HttpKernelInterface>::MAIN_REQUEST,
        ))
        .unwrap();

    assert_eq!(0, set_cookies(&response).len());
}

#[test]
fn testItSubscribesToTheOnKernelResponseEvent() {
    assert_eq!(
        vec![(
            KernelEvents::RESPONSE,
            Subscription::Method("onKernelResponse")
        )],
        ResponseListener::get_subscribed_events()
    );
}

#[test]
fn testRememberMeCookiesOfSeveralHandlersAreSentWithResponse() {
    let cookie = remember_me_cookie();
    let other_cookie = self::cookie("other_rememberme");

    let request = get_request(Some(cookie.clone()));
    request.with_mut(|r| {
        r.attributes_mut().set(
            COOKIES_ATTR_NAME,
            Value::Array(PhpArray::list([
                CookieObject::value(other_cookie.clone()),
                CookieObject::value(cookie.clone()),
            ])),
        );
    });

    let response = Handle::new(Response::default());

    ResponseListener
        .on_kernel_response(&get_event(
            request,
            response.clone(),
            <dyn HttpKernelInterface>::MAIN_REQUEST,
        ))
        .unwrap();

    assert_eq!(vec![other_cookie, cookie], set_cookies(&response));
}
