//! What the listener tests share: `getTwigMock()`, a stub kernel and the
//! events and responses they build.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Handle, PhpArray};
use symfony_http_foundation::php::{Globals, OutputCall, set_globals, with_output};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_twig_bridge::event_listener::template_attribute_listener::TemplateRenderer;

/// `$this->createStub(KernelInterface::class)`.
pub struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// `getTwigMock($render)`: `render()` returns `$render`.
pub struct TwigStub(pub &'static str);

impl TemplateRenderer for TwigStub {
    fn render(&self, _name: &str, _context: PhpArray) -> Result<Vec<u8>, twig::Error> {
        Ok(self.0.as_bytes().to_vec())
    }

    fn render_block(
        &self,
        _name: &str,
        _block: &str,
        _context: PhpArray,
    ) -> Result<Vec<u8>, twig::Error> {
        Ok(Vec::new())
    }
}

/// `getTwigMock()`.
pub fn twig(render: &'static str) -> Arc<dyn TemplateRenderer> {
    Arc::new(TwigStub(render))
}

/// `HttpKernelInterface::MAIN_REQUEST`.
pub const MAIN_REQUEST: i64 = <dyn HttpKernelInterface>::MAIN_REQUEST;
/// `HttpKernelInterface::SUB_REQUEST`.
pub const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

/// `new ResponseEvent($kernel, $request, $type, $response)`.
pub fn event(request: Request, request_type: i64, response: Response) -> ResponseEvent {
    ResponseEvent::new(
        Arc::new(StubKernel),
        Handle::new(request),
        request_type,
        Handle::new(response),
        None,
    )
}

/// `new Request([], [], ['_format' => $format])`.
pub fn request_with_format(format: &str) -> Request {
    let mut request = Request::default();
    request
        .attributes_mut()
        .set("_format", php_value::Value::string(format));
    request
}

/// What `f` echoed, in place of `ob_start()`/`ob_get_contents()`.
pub fn output_of<R>(f: impl FnOnce() -> R) -> (String, R) {
    set_globals(Globals::default());
    let result = f();
    let output: Vec<u8> = with_output(|o| {
        o.calls
            .iter()
            .filter_map(|call| match call {
                OutputCall::Echo(text) => Some(text.as_bytes().to_vec()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .concat()
    });
    (String::from_utf8_lossy(&output).into_owned(), result)
}

/// The content of a response.
pub fn content(response: &Response) -> Option<String> {
    response
        .get_content()
        .map(|c| String::from_utf8_lossy(c.as_bytes()).into_owned())
}
