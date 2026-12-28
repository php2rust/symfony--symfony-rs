//! Port of `Tests/EventListener/PsrResponseListenerTest.php`.
//!
//! Upstream: symfony/psr-http-message-bridge Tests/EventListener/PsrResponseListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
use php2rs_rustfony_psr_http_message_bridge::ResponseObject;
use php2rs_rustfony_psr_http_message_bridge::event_listener::psr_response_listener::PsrResponseListener;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response as HttpFoundationResponse;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ViewEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};

use crate::fixtures::Response;

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(HttpFoundationResponse::default()))
    }
}

fn create_event_mock(controller_result: Value) -> ViewEvent {
    ViewEvent::new(
        Arc::new(StubKernel) as KernelRef,
        Handle::new(new_request()),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        controller_result,
        None,
    )
}

#[test]
fn test_converts_controller_result() {
    let listener = PsrResponseListener::default();
    let mut event = create_event_mock(Value::Object(Arc::new(ResponseObject::new(
        Response::default(),
    ))));
    listener.on_kernel_view(&mut event).unwrap();

    assert!(event.has_response());
}

#[test]
fn test_does_not_convert_controller_result() {
    let listener = PsrResponseListener::default();
    let mut event = create_event_mock(Value::Array(PhpArray::new()));
    listener.on_kernel_view(&mut event).unwrap();
    let array_result = event.has_response();

    let mut event = create_event_mock(Value::Null);
    listener.on_kernel_view(&mut event).unwrap();

    assert_eq!((false, false), (array_result, event.has_response()));
}

/// `new Request()`.
fn new_request() -> Request {
    Request::new(Parameters::default()).unwrap()
}
