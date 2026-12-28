//! Port of Symfony\Component\HttpKernel\Tests\EventListener\AddRequestFormatsListenerTest.php.
//!
//! The mocked `Request` of `testSetAdditionalFormats` (`setFormat()`
//! expected once with the format and its MIME types) is a real request:
//! the formats are this thread's, and `getMimeTypes('csv')` reads them.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/AddRequestFormatsListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpString};
use php2rs_rustfony_http_kernel::add_request_formats_listener::AddRequestFormatsListener;
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::event::RequestEvent;
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};
use symfony_event_dispatcher::{EventSubscriber, Subscription};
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

/// `setUp()`.
fn listener() -> AddRequestFormatsListener {
    AddRequestFormatsListener::new(vec![(
        PhpString::from("csv"),
        vec![PhpString::from("text/csv"), PhpString::from("text/plain")],
    )])
}

#[test]
fn testIsAnEventSubscriber() {
    let listener: &dyn EventSubscriber = &listener();
    assert_eq!(
        AddRequestFormatsListener::get_subscribed_events(),
        listener.subscribed_events()
    );
}

#[test]
fn testRegisteredEvent() {
    assert_eq!(
        vec![(
            KernelEvents::REQUEST,
            Subscription::Prioritized("onKernelRequest", 100)
        )],
        AddRequestFormatsListener::get_subscribed_events()
    );
}

#[test]
fn testSetAdditionalFormats() {
    let request = Handle::new(Request::default());
    let event = RequestEvent::new(
        Arc::new(StubKernel),
        request,
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );

    listener().on_kernel_request(&event);

    assert_eq!(
        vec![PhpString::from("text/csv"), PhpString::from("text/plain")],
        Request::get_mime_types(b"csv")
    );
}
