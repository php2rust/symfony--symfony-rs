//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\RouterDataCollectorTest.php.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/RouterDataCollectorTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php_value::{Handle, PhpString};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use symfony_http_kernel::data_collector::{DataCollectorInterface, RouterDataCollector};
use symfony_http_kernel::event::ControllerEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};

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
    let controller = Controller::new(|_| Ok(ControllerResult::Value(php_value::Value::Null)));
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
