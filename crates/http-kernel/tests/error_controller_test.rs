//! ErrorControllerTest.php at symfony/http-kernel v8.2.2. Names and
//! assertions are PHPUnit's; the kernel mock is a struct that records its
//! calls.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ErrorControllerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::error_controller::ErrorController;
use php2rs_rustfony_http_kernel::exception::{
    HttpArgs, HttpException, PhpClass, PhpException, Throwable,
};
use php2rs_rustfony_http_kernel::http_kernel::HttpKernelInterface;
use php2rs_rustfony_http_kernel::throwable_object::throwable_of;
use symfony_error_handler::HtmlErrorRenderer;
use symfony_error_handler::error_renderer::html_error_renderer::Debug;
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

/// `getInvokeControllerDataProvider()`.
fn get_invoke_controller_data_provider()
-> Vec<(&'static str, RequestHandle, Throwable, i64, &'static str)> {
    let request = Handle::new(Request::default());
    request.with_mut(|r| r.attributes_mut().set("_format", Value::string("unknown")));
    vec![
        (
            "default status code and HTML format",
            Handle::new(Request::default()),
            PhpException::new(PhpClass::Exception, "").throwable(),
            500,
            "The server returned a \"500 Internal Server Error\".",
        ),
        (
            "custom status code",
            Handle::new(Request::default()),
            HttpException::not_found(HttpArgs::message("Page not found.")).throwable(),
            404,
            "The server returned a \"404 Not Found\".",
        ),
        (
            "default HTML format for unknown formats",
            request,
            HttpException::new(405, HttpArgs::message("Invalid request.")).throwable(),
            405,
            "The server returned a \"405 Method Not Allowed\".",
        ),
    ]
}

#[test]
fn testInvokeController() {
    for (name, _request, exception, status_code, content) in get_invoke_controller_data_provider() {
        let kernel = Arc::new(StubKernel);
        let error_renderer = Arc::new(HtmlErrorRenderer::new(Debug::Bool(false)));
        let controller = ErrorController::new(kernel, Value::Null, error_renderer);
        let response = controller.invoke(&exception).unwrap();

        assert_eq!(status_code, response.get_status_code(), "{name}");
        let page = response
            .get_content()
            .cloned()
            .unwrap_or_default()
            .to_string_lossy()
            .replace('\n', "")
            .replace("    ", "");
        assert!(page.contains(content), "{name}");
    }
}

/// `$this->createMock(HttpKernelInterface::class)` expecting one
/// `handle()` call.
struct MockKernel {
    calls: Mutex<Vec<(RequestHandle, i64)>>,
    response: ResponseHandle,
}

impl HttpKernelInterface for MockKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        request_type: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.calls
            .lock()
            .unwrap()
            .push((request.clone(), request_type));
        Ok(self.response.clone())
    }
}

#[test]
fn testPreviewController() {
    let controller_id = Value::string("error_controller");
    let code = 404;

    let response = Handle::new(Response::default());
    let kernel = Arc::new(MockKernel {
        calls: Mutex::new(Vec::new()),
        response: response.clone(),
    });

    let controller = ErrorController::new(
        kernel.clone(),
        controller_id.clone(),
        Arc::new(HtmlErrorRenderer::new(Debug::Bool(false))),
    );

    let result = controller
        .preview(&Handle::new(Request::default()), code)
        .unwrap();
    assert!(result.same(&response));

    let calls = kernel.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    let (request, request_type) = &calls[0];
    assert_eq!(<dyn HttpKernelInterface>::SUB_REQUEST, *request_type);
    request.with(|request| {
        let exception = request.attributes().get("exception", Value::Null);
        assert!(controller_id.identical(&request.attributes().get("_controller", Value::Null)));
        let exception = throwable_of(&exception).expect("a \\Throwable");
        assert_eq!(
            code,
            exception
                .downcast_ref::<HttpException>()
                .unwrap()
                .get_status_code()
        );
        assert!(
            request
                .attributes()
                .get("showException", Value::Null)
                .identical(&Value::Bool(false))
        );
    });
}
