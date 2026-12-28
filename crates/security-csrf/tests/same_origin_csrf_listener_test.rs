//! Port of Tests/SameOriginCsrfListenerTest.php. The `Session` mock is
//! [`MockSession`], which records `set()` calls.
//!
//! Upstream: symfony/security-csrf Tests/SameOriginCsrfListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_security_csrf::{Error, SameOriginCsrfListener};
use symfony_http_foundation::exception::Error as HttpError;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

use crate::mocks::{MockSession, StubKernel};

/// `setUp()`.
fn listener() -> Result<SameOriginCsrfListener, Error> {
    SameOriginCsrfListener::new("csrf-token")
}

fn response() -> Result<ResponseHandle, HttpError> {
    Ok(Handle::new(Response::new(
        None::<&str>,
        200,
        ResponseHeaderBag::empty(),
    )?))
}

fn event(request: &RequestHandle, request_type: i64, response: &ResponseHandle) -> ResponseEvent {
    ResponseEvent::new(
        Arc::new(StubKernel),
        request.clone(),
        request_type,
        response.clone(),
        None,
    )
}

/// A request with `$session` and the attribute `csrf-token` = `2 << 8`.
fn request_with_session(session: &Arc<MockSession>) -> RequestHandle {
    let request = Handle::new(Request::default());
    request.with_mut(|r| {
        r.set_session(session.clone());
        r.attributes_mut()
            .set("csrf-token", Value::from(2_i64 << 8));
    });
    request
}

#[test]
fn testOnKernelResponseClearsCookies() {
    let request = Handle::new(
        Request::new(Parameters {
            attributes: arr!["csrf-token" => 2_i64],
            cookies: arr!["csrf-token_test" => "csrf-token"],
            ..Parameters::default()
        })
        .unwrap(),
    );
    let response = response().unwrap();
    let event_main_request = event(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, &response);

    listener()
        .unwrap()
        .on_kernel_response(&event_main_request)
        .unwrap();

    assert!(response.with(|r| r.headers().has("Set-Cookie")));
}

#[test]
fn testOnKernelResponsePersistsStrategy() {
    let session = Arc::new(MockSession {
        started: true,
        ..MockSession::default()
    });
    let request = request_with_session(&session);

    let response = response().unwrap();
    let event_main_request = event(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, &response);

    listener()
        .unwrap()
        .on_kernel_response(&event_main_request)
        .unwrap();

    let sets = session.sets.lock().unwrap();
    assert_eq!(1, sets.len());
    assert_eq!("csrf-token", sets[0].0);
    assert!(Value::from(2_i64 << 8).identical(&sets[0].1));
}

#[test]
fn testOnKernelResponseDoesNothingIfSessionNotStarted() {
    let session = Arc::new(MockSession::default());
    let request = request_with_session(&session);

    let response = response().unwrap();
    let event_main_request = event(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, &response);

    listener()
        .unwrap()
        .on_kernel_response(&event_main_request)
        .unwrap();

    assert!(session.sets.lock().unwrap().is_empty());
}

#[test]
fn testOnKernelResponseIgnoresSubRequests() {
    let request = Handle::new(
        Request::new(Parameters {
            attributes: arr!["csrf-token" => 2_i64],
            ..Parameters::default()
        })
        .unwrap(),
    );
    let response = response().unwrap();
    let event_sub_request = event(&request, <dyn HttpKernelInterface>::SUB_REQUEST, &response);

    listener()
        .unwrap()
        .on_kernel_response(&event_sub_request)
        .unwrap();

    assert!(!response.with(|r| r.headers().has("Set-Cookie")));
}
