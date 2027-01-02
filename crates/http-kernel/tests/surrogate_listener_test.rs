//! SurrogateListenerTest.php at symfony/http-kernel v8.2.3, on
//! `SurrogateListener`. Names and assertions are PHPUnit's; the
//! `onKernelResponse(...)` closure is a dispatcher listener that calls it.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/SurrogateListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpString};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::event::ResponseEvent;
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_cache::Esi;
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};
use php2rs_rustfony_http_kernel::surrogate_listener::SurrogateListener;
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as _, EventDispatcher, EventDispatcherInterface as _,
    Listener,
};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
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

/// Dispatches `kernel.response` for `$content` to a listener on an `Esi`
/// surrogate; the `Surrogate-Control` header after, as `assertEquals('',
/// ...)` reads `null`.
fn surrogate_control(content: &str, request_type: i64) -> String {
    let dispatcher = EventDispatcher::new();
    let response = Handle::new(
        Response::new(
            Some(PhpString::from(content)),
            200,
            ResponseHeaderBag::empty(),
        )
        .unwrap(),
    );
    let listener = SurrogateListener::new(Some(Arc::new(Esi::new())));

    dispatcher
        .add_listener(
            KernelEvents::RESPONSE,
            Listener::closure(move |event, _, _| {
                let event = event
                    .downcast_ref::<ResponseEvent>()
                    .ok_or("unexpected event type")?;
                listener
                    .on_kernel_response(event)
                    .map_err(|e| Box::new(e) as _)
            }),
            0,
        )
        .unwrap();
    let mut event = ResponseEvent::new(
        Arc::new(StubKernel),
        Handle::new(Request::default()),
        request_type,
        response,
        None,
    );
    dispatcher
        .dispatch(&mut event, Some(KernelEvents::RESPONSE))
        .unwrap();

    event
        .get_response()
        .with(|r| r.headers().get("Surrogate-Control", None))
        .map_or_else(String::new, |v| v.to_string_lossy().into_owned())
}

#[test]
fn testFilterDoesNothingForSubRequests() {
    assert_eq!(
        "",
        surrogate_control(
            "foo <esi:include src=\"\" />",
            <dyn HttpKernelInterface>::SUB_REQUEST
        )
    );
}

#[test]
fn testFilterWhenThereIsSomeEsiIncludes() {
    assert_eq!(
        "content=\"ESI/1.0\"",
        surrogate_control(
            "foo <esi:include src=\"\" />",
            <dyn HttpKernelInterface>::MAIN_REQUEST
        )
    );
}

#[test]
fn testFilterWhenThereIsNoEsiIncludes() {
    assert_eq!(
        "",
        surrogate_control("foo", <dyn HttpKernelInterface>::MAIN_REQUEST)
    );
}
