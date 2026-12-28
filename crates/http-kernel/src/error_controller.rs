//! Port of `Symfony\Component\HttpKernel\Controller\ErrorController`:
//! renders an error page from a throwable, and previews one for a status
//! code.
//!
//! Upstream: symfony/http-kernel Controller/ErrorController.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use symfony_error_handler::ErrorRendererInterface;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Duplicate;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use crate::controller::ResponseHandle;
use crate::exception::{HttpArgs, HttpException, Throwable};
use crate::http_kernel::{HttpKernelInterface, header_values_of};
use crate::throwable_object::{ErrorView, ThrowableObject};

/// `Symfony\Component\HttpKernel\Controller\ErrorController`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Controller\\ErrorController";

/// `ErrorController`.
pub struct ErrorController {
    kernel: Arc<dyn HttpKernelInterface>,
    controller: Value,
    error_renderer: Arc<dyn ErrorRendererInterface + Send + Sync>,
}

impl std::fmt::Debug for ErrorController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ErrorController")
            .field("controller", &self.controller)
            .finish_non_exhaustive()
    }
}

impl ErrorController {
    /// `new ErrorController($kernel, $controller, $errorRenderer)`.
    pub fn new(
        kernel: Arc<dyn HttpKernelInterface>,
        controller: Value,
        error_renderer: Arc<dyn ErrorRendererInterface + Send + Sync>,
    ) -> Self {
        Self {
            kernel,
            controller,
            error_renderer,
        }
    }

    /// `__invoke($exception)`.
    pub fn invoke(&self, exception: &Throwable) -> Result<Response, Throwable> {
        let exception = self
            .error_renderer
            .render(&ErrorView(&**exception))
            .map_err(Throwable::from)?;
        let headers = ResponseHeaderBag::new(header_values_of(exception.get_headers())?)
            .map_err(|e| Arc::new(e) as Throwable)?;
        Response::new(
            Some(exception.get_as_string()),
            exception.get_status_code(),
            headers,
        )
        .map_err(|e| Arc::new(e) as Throwable)
    }

    /// `preview($request, $code)`.
    pub fn preview(&self, request: &RequestHandle, code: i64) -> Result<ResponseHandle, Throwable> {
        // This Request mimics the parameters set by
        // ErrorListener::duplicateRequest, with the additional
        // "showException" flag.
        let exception: Throwable = Arc::new(HttpException::new(
            code,
            HttpArgs::message(PhpString::from("This is a sample exception.")),
        ));
        let mut attributes = PhpArray::new();
        attributes.insert("_controller", self.controller.clone());
        attributes.insert("exception", ThrowableObject::value(exception));
        attributes.insert("logger", Value::Null);
        attributes.insert("showException", Value::Bool(false));
        let sub_request = request
            .with_mut(|request| {
                request.duplicate(Duplicate {
                    attributes: Some(attributes),
                    ..Duplicate::default()
                })
            })
            .map_err(|e| Arc::new(e) as Throwable)?;
        self.kernel.handle(
            &Handle::new(sub_request),
            <dyn HttpKernelInterface>::SUB_REQUEST,
            true,
        )
    }
}
