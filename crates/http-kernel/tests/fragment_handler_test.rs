//! FragmentHandlerTest.php and LazyLoadingFragmentHandlerTest.php at
//! symfony/http-kernel v8.2.2, on `FragmentHandler`. Names and assertions
//! are PHPUnit's; the mocked renderer is a small struct that records what
//! `render()` got, and the container holds it as a service, counting the
//! times it is taken.
//!
//! Upstream: symfony/http-kernel Tests/Fragment/FragmentHandlerTest.php Tests/DependencyInjection/LazyLoadingFragmentHandlerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::exception::{
    HttpException, PhpException, Throwable, class_of, instance_of, message_of,
};
use php2rs_rustfony_http_kernel::fragment::{
    FragmentHandler, FragmentRendererInterface, FragmentRendererObject, FragmentUri,
};
use psr_container::ContainerInterface;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;

use crate::request_equals::request_equals;

/// A stub or mock of `FragmentRendererInterface` named `foo`.
struct Renderer {
    response: (Option<&'static str>, i64),
    calls: Mutex<Vec<(FragmentUri, RequestHandle, PhpArray)>>,
    names: AtomicUsize,
}

impl Renderer {
    fn new(content: &'static str, status: i64) -> Arc<Self> {
        Arc::new(Self {
            response: (Some(content), status),
            calls: Mutex::default(),
            names: AtomicUsize::new(0),
        })
    }
}

impl FragmentRendererInterface for Renderer {
    fn render(
        &self,
        uri: FragmentUri,
        request: &RequestHandle,
        options: &PhpArray,
    ) -> Result<ResponseHandle, Throwable> {
        self.calls
            .lock()
            .unwrap()
            .push((uri, request.clone(), options.clone()));
        Ok(Handle::new(
            Response::new(self.response.0, self.response.1, ResponseHeaderBag::empty()).unwrap(),
        ))
    }

    fn get_name(&self) -> PhpString {
        self.names.fetch_add(1, Ordering::SeqCst);
        PhpString::from("foo")
    }
}

fn request_stack() -> RequestStack {
    let request_stack = RequestStack::default();
    request_stack.push(Handle::new(Request::create("/").unwrap()));
    request_stack
}

fn get_handler(renderer: &Arc<Renderer>) -> FragmentHandler {
    let handler = FragmentHandler::new(request_stack(), Vec::new(), false);
    handler.add_renderer(renderer.clone());
    handler
}

#[test]
fn testRenderWhenRendererDoesNotExist() {
    let handler = FragmentHandler::new(request_stack(), Vec::new(), false);
    let e = handler
        .render("/".into(), "foo", PhpArray::new())
        .unwrap_err();
    assert!(instance_of(e.as_ref(), "InvalidArgumentException"));
}

#[test]
fn testRenderWithUnknownRenderer() {
    let handler = get_handler(&Renderer::new("foo", 200));

    let e = handler
        .render("/".into(), "bar", PhpArray::new())
        .unwrap_err();
    assert!(instance_of(e.as_ref(), "InvalidArgumentException"));
}

#[test]
fn testDeliverWithUnsuccessfulResponse() {
    let handler = get_handler(&Renderer::new("foo", 404));
    let e = handler
        .render("/".into(), "foo", PhpArray::new())
        .unwrap_err();

    assert!(instance_of(e.as_ref(), "Exception"));
    assert!(instance_of(e.as_ref(), "RuntimeException"));
    let e = e.downcast_ref::<PhpException>().unwrap();
    assert_eq!(0, e.get_code());
    assert_eq!(
        "Error when rendering \"http://localhost/\" (Status code is 404).",
        message_of(e).to_string_lossy()
    );

    let previous_exception = e.get_previous().unwrap();
    assert_eq!(
        "Symfony\\Component\\HttpKernel\\Exception\\HttpException",
        class_of(previous_exception.as_ref())
    );
    let previous_exception = previous_exception.downcast_ref::<HttpException>().unwrap();
    assert_eq!(404, previous_exception.get_status_code());
    assert_eq!(0, previous_exception.get_code());
}

#[test]
fn testRender() {
    let expected_request = Handle::new(Request::create("/").unwrap());
    let renderer = Renderer::new("foo", 200);
    let handler = get_handler(&renderer);

    assert_eq!(
        Some(PhpString::from("foo")),
        handler
            .render("/".into(), "foo", php_array! { "foo" => "foo" })
            .unwrap()
    );

    let calls = renderer.calls.lock().unwrap();
    assert_eq!(1, calls.len());
    let (uri, request, options) = &calls[0];
    assert_eq!(&FragmentUri::Uri(PhpString::from("/")), uri);
    assert!(request_equals(&expected_request, request));
    assert_eq!(
        &php_array! { "foo" => "foo", "ignore_errors" => true },
        options
    );
}

/// `new Container()` with `set('foo', $renderer)`, counting the times
/// `get()` is called.
struct Container {
    renderer: Value,
    gets: AtomicUsize,
}

impl ContainerInterface for Container {
    fn get(&self, id: &[u8]) -> Result<Value, Throwable> {
        assert_eq!(b"foo", id);
        self.gets.fetch_add(1, Ordering::SeqCst);
        Ok(self.renderer.clone())
    }

    fn has(&self, id: &[u8]) -> bool {
        id == b"foo"
    }
}

#[test]
fn LazyLoadingFragmentHandlerTest_testRender() {
    let renderer = Arc::new(Renderer {
        response: (None, 200),
        calls: Mutex::default(),
        names: AtomicUsize::new(0),
    });

    let container = Arc::new(Container {
        renderer: FragmentRendererObject::value(renderer.clone()),
        gets: AtomicUsize::new(0),
    });

    let handler = FragmentHandler::lazy_loading(container.clone(), request_stack(), false);

    handler
        .render("/foo".into(), "foo", PhpArray::new())
        .unwrap();

    // second call should not lazy-load anymore (see once() above on the get() method)
    handler
        .render("/foo".into(), "foo", PhpArray::new())
        .unwrap();

    assert_eq!(1, renderer.names.load(Ordering::SeqCst));
    assert_eq!(1, container.gets.load(Ordering::SeqCst));
}
