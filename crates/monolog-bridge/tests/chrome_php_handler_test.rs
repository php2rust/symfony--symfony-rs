//! Port of Symfony\Bridge\Monolog\Tests\Handler\ChromePhpHandlerTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Handler/ChromePhpHandlerTest.php

use std::sync::Arc;

use monolog::Level;
use php2rs_rustfony_monolog_bridge::handler::ChromePhpHandler;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

use crate::stub_kernel::StubKernel;

#[test]
fn testOnKernelResponseShouldNotTriggerDeprecation() {
    let mut request = Request::create("/").unwrap();
    request.headers_mut().remove("User-Agent");
    let response =
        ResponseHandle::new(Response::new(Some("foo"), 200, ResponseHeaderBag::empty()).unwrap());
    let event = ResponseEvent::new(
        Arc::new(StubKernel),
        RequestHandle::new(request),
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        response,
        None,
    );

    // No PHP deprecation (and no panic): a missing User-Agent is read as ''.
    let listener = ChromePhpHandler::new(Level::Debug, true, false).unwrap();
    listener.on_kernel_response(&event);
}
