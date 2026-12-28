//! Port of Symfony\Bundle\FrameworkBundle\Tests\DataCollector\RouterDataCollectorTest.php.
//!
//! The controller of the event is `new RedirectController()`: a PHP object
//! of that class (the callable a controller resolver keeps).
//!
//! Upstream: symfony/framework-bundle Tests/DataCollector/RouterDataCollectorTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpString, Value};
use php2rs_rustfony_framework_bundle::data_collector::router_data_collector::{
    REDIRECT_CONTROLLER, router_data_collector,
};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::redirect_response::RedirectResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use symfony_http_kernel::data_collector::DataCollectorInterface;
use symfony_http_kernel::event::ControllerEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};

/// `$this->createStub(KernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// `createControllerEvent($request)`: the controller is `new
/// RedirectController()`.
fn create_controller_event(request: &RequestHandle) -> ControllerEvent {
    let kernel: KernelRef = Arc::new(StubKernel);
    let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null))).with_callable(
        ServiceObject::new(REDIRECT_CONTROLLER)
            .implements(REDIRECT_CONTROLLER)
            .into_value(),
    );
    ControllerEvent::new(kernel, controller, request.clone(), None)
}

fn redirect() -> Response {
    RedirectResponse::new("http://test.com/redirect", 302, Vec::<(&str, &str)>::new())
        .expect("redirect")
        .into()
}

#[test]
fn testRouteRedirectControllerNoRouteAtrribute() {
    let mut collector = router_data_collector();

    let request: RequestHandle =
        Handle::new(Request::create("http://test.com/foo?bar=baz").expect("request"));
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
fn testRouteRedirectControllerWithRouteAttribute() {
    let mut collector = router_data_collector();

    let request: RequestHandle =
        Handle::new(Request::create("http://test.com/foo?bar=baz").expect("request"));
    request.with_mut(|r| {
        r.attributes_mut()
            .set("_route", Value::from("current-route"));
    });

    let response = redirect();

    let event = create_controller_event(&request);

    collector.on_kernel_controller(&event);
    request.with(|r| collector.collect(r, &response, None));

    assert!(collector.get_redirect());
    assert_eq!(
        Some(PhpString::from("http://test.com/redirect")),
        collector.get_target_url()
    );
    assert_eq!(
        Some(PhpString::from("current-route")),
        collector.get_target_route()
    );
}
