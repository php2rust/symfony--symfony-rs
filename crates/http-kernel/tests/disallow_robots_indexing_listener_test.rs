//! Port of Symfony\Component\HttpKernel\Tests\EventListener\DisallowRobotsIndexingListenerTest.php.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/DisallowRobotsIndexingListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpString};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::disallow_robots_indexing_listener::DisallowRobotsIndexingListener;
use php2rs_rustfony_http_kernel::event::ResponseEvent;
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_kernel::HttpKernelInterface;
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

/// `provideResponses()`: the expected header, and the response.
fn provide_responses() -> Vec<(&'static str, Option<&'static str>, Response)> {
    vec![
        ("No header", Some("noindex"), Response::default()),
        (
            "Header already set",
            Some("something else"),
            Response::new(
                Some(PhpString::from("")),
                204,
                ResponseHeaderBag::new([("X-Robots-Tag", "something else")]).unwrap(),
            )
            .unwrap(),
        ),
    ]
}

#[test]
fn testInvoke() {
    for (name, expected, response) in provide_responses() {
        let response = Handle::new(response);
        let listener = DisallowRobotsIndexingListener;
        let event = ResponseEvent::new(
            Arc::new(StubKernel),
            Handle::new(Request::default()),
            <dyn HttpKernelInterface>::MAIN_REQUEST,
            response.clone(),
            None,
        );
        listener.on_response(&event).unwrap();

        assert_eq!(
            expected.map(PhpString::from),
            response.with(|r| r.headers().get("X-Robots-Tag", None)),
            "{name}: Header doesn't match expectations"
        );
    }
}
