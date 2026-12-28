//! Port of Symfony\Component\HttpKernel\Tests\EventListener\ValidateRequestListenerTest.php.
//!
//! `tearDown()`'s `Request::setTrustedProxies([], -1)` runs at the end of
//! the test (the trusted proxies are this thread's).
//!
//! Upstream: symfony/http-kernel Tests/EventListener/ValidateRequestListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::event::RequestEvent;
use php2rs_rustfony_http_kernel::exception::{Throwable, class_of};
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};
use php2rs_rustfony_http_kernel::validate_request_listener::ValidateRequestListener;
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface, EventDispatcher, EventDispatcherInterface, Listener, Object,
};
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

#[test]
fn testListenerThrowsWhenMainRequestHasInconsistentClientIps() {
    let dispatcher = EventDispatcher::new();
    let mut request = Request::default();
    Request::set_trusted_proxies(
        ["1.1.1.1"],
        Request::HEADER_X_FORWARDED_FOR | Request::HEADER_FORWARDED,
    )
    .unwrap();
    request
        .server_mut()
        .set("REMOTE_ADDR", Value::string("1.1.1.1"));
    request
        .headers_mut()
        .set(b"FORWARDED", "for=2.2.2.2", true)
        .unwrap();
    request
        .headers_mut()
        .set(b"X_FORWARDED_FOR", "3.3.3.3", true)
        .unwrap();

    let listener: Object = Arc::new(ValidateRequestListener);
    dispatcher
        .add_listener(
            KernelEvents::REQUEST,
            Listener::method(&listener, "onKernelRequest"),
            0,
        )
        .unwrap();
    let mut event = RequestEvent::new(
        Arc::new(StubKernel),
        Handle::new(request),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );
    let error = dispatcher
        .dispatch(&mut event, Some(KernelEvents::REQUEST))
        .unwrap_err();

    Request::set_trusted_proxies(Vec::<&str>::new(), -1).unwrap();
    let thrown = error.downcast_ref::<Throwable>().unwrap();
    assert_eq!(
        "Symfony\\Component\\HttpFoundation\\Exception\\ConflictingHeadersException",
        class_of(thrown.as_ref())
    );
}
