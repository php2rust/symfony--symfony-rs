//! Port of `Tests/EventListener/CookieClearingLogoutListenerTest.php`.
//!
//! Upstream: symfony/security-http Tests/EventListener/CookieClearingLogoutListenerTest.php

use php2rs_compatibility_tools::value::{Handle, Key};
use php2rs_rustfony_security_http::event::LogoutEvent;
use php2rs_rustfony_security_http::event_listener::{CookieClearingLogoutListener, CookieData};
use symfony_http_foundation::cookie::SameSite;
use symfony_http_foundation::header_bag::{Cookies, ResponseHeaderBag};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;

use crate::common::{request, response_event};

#[test]
fn testLogout() {
    let response = Handle::new(Response::default());
    let mut event = LogoutEvent::new(request(), None);
    event.set_response(response.clone());

    let listener = CookieClearingLogoutListener::new(vec![
        (
            "foo".to_owned(),
            CookieData {
                path: Some("/foo".to_owned()),
                domain: Some("foo.foo".to_owned()),
                secure: Some(true),
                samesite: Some("strict".to_owned()),
                partitioned: Some(true),
            },
        ),
        ("foo2".to_owned(), CookieData::default()),
    ]);

    let cookies = response.with(|r| r.headers().get_cookies(ResponseHeaderBag::COOKIES_FLAT));
    let Cookies::Flat(cookies) = cookies.unwrap() else {
        panic!("flat cookies");
    };
    assert_eq!(0, cookies.len());

    listener.on_logout(&event).unwrap();

    let cookies = response.with(|r| r.headers().get_cookies(ResponseHeaderBag::COOKIES_ARRAY));
    let Cookies::Array(cookies) = cookies.unwrap() else {
        panic!("array cookies");
    };
    assert_eq!(2, cookies.len());

    let cookie = cookies
        .get(&Key::from("foo.foo"))
        .and_then(|paths| paths.get(&Key::from("/foo")))
        .and_then(|names| names.get(&Key::from("foo")))
        .unwrap();
    assert_eq!("foo", cookie.name().to_string_lossy());
    assert_eq!("/foo", cookie.path().to_string_lossy());
    assert_eq!(
        Some("foo.foo".into()),
        cookie.domain().map(|d| d.to_string_lossy().into_owned())
    );
    assert_eq!(Some(SameSite::Strict), cookie.same_site());
    assert!(cookie.is_secure());
    assert!(cookie.is_partitioned());
    assert!(cookie.is_cleared());

    let cookie = cookies
        .get(&Key::from(""))
        .and_then(|paths| paths.get(&Key::from("/")))
        .and_then(|names| names.get(&Key::from("foo2")))
        .unwrap();
    assert!(cookie.name().to_string_lossy().starts_with("foo2"));
    assert_eq!("/", cookie.path().to_string_lossy());
    assert_eq!(None, cookie.domain());
    assert_eq!(None, cookie.same_site());
    assert!(!cookie.is_secure());
    assert!(!cookie.is_partitioned());
    assert!(cookie.is_cleared());
}

#[test]
fn testLogoutWithoutResponse() {
    let request_handle = request();
    let listener = CookieClearingLogoutListener::new(vec![(
        "foo".to_owned(),
        CookieData {
            path: Some("/foo".to_owned()),
            domain: Some("foo.foo".to_owned()),
            ..CookieData::default()
        },
    )]);

    listener
        .on_logout(&LogoutEvent::new(request_handle.clone(), None))
        .unwrap();

    let cookies = |response: &ResponseHandle| {
        let cookies = response.with(|r| r.headers().get_cookies(ResponseHeaderBag::COOKIES_FLAT));
        let Cookies::Flat(cookies) = cookies.unwrap() else {
            panic!("flat cookies");
        };
        cookies
    };

    let other_response = Handle::new(Response::default());
    listener
        .on_kernel_response(&response_event(&request(), &other_response))
        .unwrap();
    assert_eq!(0, cookies(&other_response).len());

    let response = Handle::new(Response::default());
    listener
        .on_kernel_response(&response_event(&request_handle, &response))
        .unwrap();
    let cleared = cookies(&response);
    assert_eq!(1, cleared.len());
    assert_eq!("foo", cleared[0].name().to_string_lossy());
    assert!(cleared[0].is_cleared());

    let response = Handle::new(Response::default());
    listener
        .on_kernel_response(&response_event(&request_handle, &response))
        .unwrap();
    assert_eq!(0, cookies(&response).len());
}
