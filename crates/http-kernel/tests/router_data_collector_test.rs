//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\RouterDataCollectorTest.php.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/RouterDataCollectorTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpString};
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use php2rs_rustfony_http_kernel::data_collector::{DataCollectorInterface, RouterDataCollector};
use php2rs_rustfony_http_kernel::event::ControllerEvent;
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// `createControllerEvent($request)`: the controller is `static function
/// () {}`.
fn create_controller_event(request: &RequestHandle) -> ControllerEvent {
    let kernel: KernelRef = Arc::new(StubKernel);
    let controller = Controller::new(|_| {
        Ok(ControllerResult::Value(
            php2rs_compatibility_tools::value::Value::Null,
        ))
    });
    ControllerEvent::new(kernel, controller, request.clone(), None)
}

fn request() -> RequestHandle {
    Handle::new(Request::create("http://test.com/foo?bar=baz").expect("request"))
}

fn redirect() -> Response {
    RedirectResponse::new("http://test.com/redirect", 302, Vec::<(&str, &str)>::new())
        .expect("redirect")
        .into()
}

#[test]
fn testRouteRedirectResponse() {
    let mut collector = RouterDataCollector::new();

    let request = request();
    let response = redirect();

    let event = create_controller_event(&request);

    collector.on_kernel_controller(&event);
    request.with(|r| collector.collect(r, &response, None));

    assert!(collector.get_redirect());
    assert_eq!(
        Some(PhpString::from("http://test.com/redirect")),
        collector.get_target_url()
    );
    assert_eq!(Some(PhpString::from("n/a")), collector.get_target_route());
}

#[test]
fn testRouteNotRedirectResponse() {
    let mut collector = RouterDataCollector::new();

    let request = request();
    let response = Response::new(Some("test"), 200, ResponseHeaderBag::empty()).expect("response");

    let event = create_controller_event(&request);

    collector.on_kernel_controller(&event);
    request.with(|r| collector.collect(r, &response, None));

    assert!(!collector.get_redirect());
    assert_eq!(None, collector.get_target_url());
    assert_eq!(None, collector.get_target_route());
}

#[test]
fn testReset() {
    let mut collector = RouterDataCollector::new();

    // Fill Collector
    let request = request();
    let response = redirect();
    let event = create_controller_event(&request);
    collector.on_kernel_controller(&event);
    request.with(|r| collector.collect(r, &response, None));

    collector.reset();

    assert!(!collector.get_redirect());
    assert_eq!(None, collector.get_target_url());
    assert_eq!(None, collector.get_target_route());
}

#[test]
fn testGetName() {
    let collector = RouterDataCollector::new();

    assert_eq!("router", collector.get_name());
}

#[test]
fn testCollectClearsPreviousRedirectData() {
    let create = |uri: &str| Handle::new(Request::create(uri).unwrap());
    let redirect_to = |uri: &str| -> Response {
        RedirectResponse::new(uri, 302, Vec::<(&str, &str)>::new())
            .unwrap()
            .into()
    };
    let mut collector = RouterDataCollector::new();
    let sub_request = create("http://test.com/sub");
    collector.on_kernel_controller(&create_controller_event(&sub_request));
    let mut collected = |request: &RequestHandle, response: &Response| {
        request.with(|r| collector.collect(r, response, None));
        (
            collector.get_redirect(),
            collector.get_target_url(),
            collector.get_target_route(),
        )
    };

    assert_eq!(
        (
            true,
            Some(PhpString::from("http://test.com/redirect")),
            Some(PhpString::from("n/a"))
        ),
        collected(&sub_request, &redirect_to("http://test.com/redirect"))
    );

    let second_redirect = create("http://test.com/second");
    assert_eq!(
        (true, Some(PhpString::from("http://test.com/other")), None),
        collected(&second_redirect, &redirect_to("http://test.com/other"))
    );

    let main_request = create("http://test.com/main");
    assert_eq!(
        (false, None, None),
        collected(
            &main_request,
            &Response::new(Some("ok"), 200, ResponseHeaderBag::empty()).unwrap()
        )
    );
}
