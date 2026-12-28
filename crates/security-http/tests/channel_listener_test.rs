//! Port of `Tests/Firewall/ChannelListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/Firewall/ChannelListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray};
use php2rs_rustfony_security_http::access_map::AccessMap;
use php2rs_rustfony_security_http::firewall::{ChannelListener, FirewallListenerInterface};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::scheme_request_matcher::SchemeRequestMatcher;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

use crate::common::kernel;

const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;

fn create(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

fn listener(scheme: &str, channel: &str) -> ChannelListener {
    let mut access_map = AccessMap::new();
    access_map.add(
        Some(Arc::new(SchemeRequestMatcher::new([scheme]))),
        PhpArray::new(),
        Some(channel),
    );
    ChannelListener::new(Arc::new(access_map), None, 80, 443)
}

/// `$event->getResponse()->getTargetUrl()` after `authenticate($event)`;
/// the redirect's target is its `Location` header.
fn target_url(listener: &ChannelListener, request: RequestHandle) -> String {
    let mut event = RequestEvent::new(kernel(), request, Some(MAIN_REQUEST));
    listener.authenticate(&mut event).unwrap();
    let response = event.get_response().expect("a response");
    response.with(|response| {
        assert_eq!(301, response.get_status_code());
        response
            .headers()
            .get("Location", None)
            .expect("a redirect")
            .to_string_lossy()
            .into_owned()
    })
}

#[test]
fn testHandleWithNotSecuredRequestAndHttpChannel() {
    let request = create("http://symfony.com");
    let listener = listener("https", "http");
    assert_eq!(Some(false), listener.supports(&request).unwrap());
}

#[test]
fn testHandleWithSecuredRequestAndHttpsChannel() {
    let request = create("https://symfony.com");
    let listener = listener("http", "https");
    assert_eq!(Some(false), listener.supports(&request).unwrap());
}

#[test]
fn testHandleWithNotSecuredRequestAndHttpsChannel() {
    let request = create("http://symfony.com");
    let listener = listener("http", "https");
    assert_eq!(Some(true), listener.supports(&request).unwrap());

    assert_eq!("https://symfony.com/", target_url(&listener, request));
}

#[test]
fn testHandleWithSecuredRequestAndHttpChannel() {
    let request = create("https://symfony.com");
    let listener = listener("https", "http");
    assert_eq!(Some(true), listener.supports(&request).unwrap());

    assert_eq!("http://symfony.com/", target_url(&listener, request));
}

#[test]
fn testSupportsWithoutHeaders() {
    let request = create("http://symfony.com");
    request.with_mut(|r| {
        r.headers_mut().replace(Vec::<(&str, &str)>::new()).unwrap();
    });
    let listener = listener("http", "https");

    assert_eq!(Some(true), listener.supports(&request).unwrap());
}
