//! InlineFragmentRendererTest.php at symfony/http-kernel v8.2.2, on
//! `InlineFragmentRenderer`. Names and assertions are PHPUnit's.
//!
//! Adapted where PHP has something Rust has not:
//! - the stubbed and mocked kernels are a struct running a closure and
//!   counting its calls; `getKernelExpectingRequest()`'s callback is
//!   `request_equals` (PHP's `==` on the two requests);
//! - the mocked dispatcher is an `EventDispatcher` with a listener that
//!   records the `kernel.exception` events;
//! - `testExceptionInSubRequestsDoesNotMangleOutputBuffers` reads the
//!   output buffers of `php::Output`: the main buffer is still open, and
//!   the sub-request's (with `bar`) was cleaned;
//! - `new ControllerResolver()` and `new ArgumentResolver()` (not ported)
//!   are a resolver that looks `_controller` closures up by name and one
//!   that gives no arguments, as in `RouterListenerTest`.
//!
//! Upstream: symfony/http-kernel Tests/Fragment/InlineFragmentRendererTest.php

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_http_kernel::controller::{
    ArgumentResolverInterface, Controller, ControllerResolverInterface, ControllerResult,
    Parameter, ResponseHandle,
};
use php2rs_rustfony_http_kernel::controller_reference::ControllerReference;
use php2rs_rustfony_http_kernel::event::{ExceptionEvent, RequestEvent};
use php2rs_rustfony_http_kernel::exception::{
    PhpClass, PhpException, Throwable, instance_of, same,
};
use php2rs_rustfony_http_kernel::fragment::{
    FragmentRendererInterface, FragmentUri, InlineFragmentRenderer,
};
use php2rs_rustfony_http_kernel::http_kernel::{
    HttpKernel, HttpKernelInterface, KernelEvents, KernelRef, Options,
};
use php2rs_rustfony_http_kernel::router_listener::{
    Matcher, Options as RouterOptions, RouterListener, UrlMatcherInterface,
};
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface, Listener};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::php::{
    Globals, OutputBuffer, OutputCall, PHP_OUTPUT_HANDLER_CLEANABLE, PHP_OUTPUT_HANDLER_FLUSHABLE,
    PHP_OUTPUT_HANDLER_REMOVABLE, set_globals, with_output,
};
use symfony_http_foundation::request::{Create, Request};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_routing::request_context::RequestContext;

use crate::http_cache::{body_read_with_input, create_with};
use crate::request_equals::request_equals;

const SUB_REQUEST: i64 = <dyn HttpKernelInterface>::SUB_REQUEST;

type Handler = Box<dyn Fn(&RequestHandle) -> Result<ResponseHandle, Throwable> + Send + Sync>;

/// A stub or mock of `HttpKernelInterface`, counting its calls.
struct Kernel {
    handle: Handler,
    calls: AtomicUsize,
}

impl Kernel {
    fn new(
        handle: impl Fn(&RequestHandle) -> Result<ResponseHandle, Throwable> + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            handle: Box::new(handle),
            calls: AtomicUsize::new(0),
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl HttpKernelInterface for Kernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        (self.handle)(request)
    }
}

fn response(content: &str) -> ResponseHandle {
    Handle::new(Response::new(Some(content), 200, ResponseHeaderBag::empty()).unwrap())
}

fn runtime(message: &str) -> Throwable {
    PhpException::new(PhpClass::RuntimeException, message).throwable()
}

fn create(uri: &str) -> RequestHandle {
    Handle::new(Request::create(uri).unwrap())
}

/// `getKernel($returnValue)` for a response.
fn get_kernel(response: ResponseHandle) -> Arc<Kernel> {
    Kernel::new(move |_| Ok(response.clone()))
}

/// `getKernel($exception)`.
fn get_throwing_kernel(e: Throwable) -> Arc<Kernel> {
    Kernel::new(move |_| Err(e.clone()))
}

/// `getKernelExpectingRequest($expectedRequest, $trustedHeaderSet)`; the
/// default set is -1.
fn get_kernel_expecting_request(
    expected_request: RequestHandle,
    trusted_header_set: i64,
) -> Arc<Kernel> {
    expected_request.with_mut(|r| {
        r.server_mut().set(
            Request::SUB_REQUEST_TRUSTED_HEADER_SET,
            Value::Int(trusted_header_set),
        );
    });
    Kernel::new(move |request| {
        assert!(request_equals(&expected_request, request));
        Ok(response("foo"))
    })
}

fn content(response: &ResponseHandle) -> String {
    response
        .with(|r| r.get_content().cloned().unwrap_or_default())
        .to_string_lossy()
        .into_owned()
}

fn render(
    strategy: &InlineFragmentRenderer,
    uri: impl Into<FragmentUri>,
    request: &RequestHandle,
    options: &PhpArray,
) -> Result<ResponseHandle, Throwable> {
    strategy.render(uri.into(), request, options)
}

fn set(request: &RequestHandle, server: &[(&str, &str)], headers: &[(&str, &str)]) {
    request.with_mut(|r| {
        for (key, value) in server {
            r.server_mut().set(key, Value::string(*value));
        }
        for (key, value) in headers {
            r.headers_mut().set(key.as_bytes(), *value, true).unwrap();
        }
    });
}

/// The `x-forwarded-for` and `forwarded` headers the sub-request gets.
fn forwarded(expected: &RequestHandle, x_forwarded_for: bool) {
    if x_forwarded_for {
        set(
            expected,
            &[("HTTP_X_FORWARDED_FOR", "127.0.0.1")],
            &[("x-forwarded-for", "127.0.0.1")],
        );
    }
    set(
        expected,
        &[(
            "HTTP_FORWARDED",
            "for=\"127.0.0.1\";host=\"localhost\";proto=http",
        )],
        &[(
            "forwarded",
            "for=\"127.0.0.1\";host=\"localhost\";proto=http",
        )],
    );
}

fn x_forwarded_for_is_trusted() -> bool {
    Request::HEADER_X_FORWARDED_FOR & Request::get_trusted_header_set() != 0
}

#[test]
fn testRender() {
    let strategy = InlineFragmentRenderer::new(get_kernel(response("foo")), None);

    assert_eq!(
        "foo",
        content(&render(&strategy, "/", &create("/"), &PhpArray::new()).unwrap())
    );
}

#[test]
fn testRenderWithControllerReference() {
    let strategy = InlineFragmentRenderer::new(get_kernel(response("foo")), None);

    assert_eq!(
        "foo",
        content(
            &render(
                &strategy,
                ControllerReference::new("main_controller", PhpArray::new(), PhpArray::new()),
                &create("/"),
                &PhpArray::new()
            )
            .unwrap()
        )
    );
}

#[test]
fn testRenderWithObjectsAsAttributes() {
    let object = Value::Object(Arc::new(GenericObject::new("stdClass", PhpArray::new())));

    let sub_request =
        create("/_fragment?_path=_format%3Dhtml%26_locale%3Den%26_controller%3Dmain_controller");
    sub_request.with_mut(|r| {
        r.attributes_mut().replace(php_array! {
            "object" => object.clone(),
            "_format" => "html",
            "_controller" => "main_controller",
            "_locale" => "en",
        });
    });
    forwarded(&sub_request, true);

    let strategy = InlineFragmentRenderer::new(get_kernel_expecting_request(sub_request, -1), None);

    assert_eq!(
        "foo",
        content(
            &render(
                &strategy,
                ControllerReference::new(
                    "main_controller",
                    php_array! { "object" => object },
                    PhpArray::new()
                ),
                &create("/"),
                &PhpArray::new()
            )
            .unwrap()
        )
    );
}

#[test]
fn testRenderWithTrustedHeaderDisabled() {
    Request::set_trusted_proxies(Vec::<&str>::new(), 0).unwrap();

    let expected_sub_request = create("/");
    set(
        &expected_sub_request,
        &[("HTTP_X_FORWARDED_FOR", "127.0.0.1")],
        &[("x-forwarded-for", "127.0.0.1")],
    );

    let strategy = InlineFragmentRenderer::new(
        get_kernel_expecting_request(expected_sub_request, Request::HEADER_X_FORWARDED_FOR),
        None,
    );
    assert_eq!(
        "foo",
        content(&render(&strategy, "/", &create("/"), &PhpArray::new()).unwrap())
    );

    Request::set_trusted_proxies(Vec::<&str>::new(), -1).unwrap();
}

/// The recorded events' request, request type and throwable.
type Recorded = Arc<Mutex<Vec<(RequestHandle, Option<i64>, Throwable)>>>;

/// A dispatcher recording the `kernel.exception` events.
fn recording_dispatcher() -> (Arc<EventDispatcher>, Recorded) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let dispatcher = Arc::new(EventDispatcher::new());
    let recorded = events.clone();
    dispatcher
        .add_listener(
            KernelEvents::EXCEPTION,
            Listener::closure(move |event, name, _| {
                assert_eq!(KernelEvents::EXCEPTION, name);
                let event = event
                    .downcast_mut::<ExceptionEvent>()
                    .ok_or("unexpected event type")?;
                recorded.lock().unwrap().push((
                    event.get_request().clone(),
                    event.get_request_type(),
                    event.get_throwable().clone(),
                ));
                Ok(())
            }),
            0,
        )
        .unwrap();
    (dispatcher, events)
}

#[test]
fn testRenderExceptionNoIgnoreErrors() {
    let (dispatcher, events) = recording_dispatcher();

    let logger = Arc::new(TestLogger::default());

    let strategy =
        InlineFragmentRenderer::new(get_throwing_kernel(runtime("foo")), Some(dispatcher))
            .with_logger(Some(logger.clone()));

    let e = render(&strategy, "/", &create("/"), &PhpArray::new()).unwrap_err();
    assert!(instance_of(e.as_ref(), "RuntimeException"));
    assert!(logger.0.lock().unwrap().is_empty());
    assert!(events.lock().unwrap().is_empty());
}

#[test]
fn testRenderExceptionIgnoreErrors() {
    let exception = runtime("foo");
    let kernel = get_throwing_kernel(exception.clone());
    let request = create("/");
    let (dispatcher, events) = recording_dispatcher();

    let strategy = InlineFragmentRenderer::new(kernel, Some(dispatcher));

    assert_eq!(
        "",
        content(
            &render(
                &strategy,
                "/",
                &request,
                &php_array! { "ignore_errors" => true }
            )
            .unwrap()
        )
    );

    let events = events.lock().unwrap();
    assert_eq!(1, events.len());
    let (event_request, request_type, throwable) = &events[0];
    assert!(event_request.same(&request));
    assert_eq!(Some(SUB_REQUEST), *request_type);
    assert!(same(&exception, throwable));
}

#[test]
fn testRenderExceptionIgnoreErrorsWithAlt() {
    let first_call = Arc::new(Mutex::new(true));
    let strategy = InlineFragmentRenderer::new(
        Kernel::new(move |_| {
            let mut first = first_call.lock().unwrap();
            if *first {
                *first = false;

                return Err(runtime("foo"));
            }

            Ok(response("bar"))
        }),
        None,
    );

    assert_eq!(
        "bar",
        content(
            &render(
                &strategy,
                "/",
                &create("/"),
                &php_array! { "ignore_errors" => true, "alt" => "/foo" }
            )
            .unwrap()
        )
    );
}

/// A mock of `LoggerInterface`: keeps its calls.
#[derive(Default)]
struct TestLogger(Mutex<Vec<(LogLevel, String, Context)>>);

impl LoggerInterface for TestLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.0
            .lock()
            .unwrap()
            .push((level, message.to_owned(), context));
    }
}

/// A kernel that answers `bar` to `/foo` and throws for other paths.
fn get_kernel_throwing_but_for_foo(exception: Throwable) -> Arc<Kernel> {
    Kernel::new(move |request| {
        if request.with_mut(|r| r.get_path_info().unwrap()).as_bytes() == b"/foo" {
            Ok(response("bar"))
        } else {
            Err(exception.clone())
        }
    })
}

/// `new \RuntimeException($message)`, created in this file at the line 12.
fn located(message: &str) -> Throwable {
    PhpException::new(PhpClass::RuntimeException, message)
        .with_location(file!(), 12)
        .throwable()
}

/// Expects one warning with the exception in its context.
fn assert_logged(logger: &TestLogger, message: &str) {
    let calls = logger.0.lock().unwrap();
    let [(LogLevel::Warning, actual, context)] = calls.as_slice() else {
        panic!("{calls:?}")
    };
    assert_eq!(message, actual);
    assert!(matches!(
        context.as_slice(),
        [(key, ContextValue::Value(Value::Object(_)))] if key == "exception"
    ));
}

fn render_with_alt(
    exception: Throwable,
    dispatcher: Option<Arc<EventDispatcher>>,
    uri: impl Into<FragmentUri>,
    logger: &Arc<TestLogger>,
) -> String {
    let strategy = InlineFragmentRenderer::new(
        get_kernel_throwing_but_for_foo(exception),
        dispatcher.map(|dispatcher| dispatcher as _),
    )
    .with_logger(Some(logger.clone()));
    content(
        &render(
            &strategy,
            uri,
            &create("/"),
            &php_array! { "alt" => "/foo" },
        )
        .unwrap(),
    )
}

#[test]
fn testRenderExceptionWithAltIsLogged() {
    let (dispatcher, events) = recording_dispatcher();
    let logger = Arc::new(TestLogger::default());

    assert_eq!(
        "bar",
        render_with_alt(located("foo"), Some(dispatcher), "/", &logger)
    );

    assert!(events.lock().unwrap().is_empty());
    assert_logged(
        &logger,
        "Exception thrown when rendering the \"/\" fragment, using its \"alt\" URI instead (RuntimeException: foo at inline_fragment_renderer_test.rs line 12)",
    );
}

#[test]
fn testRenderExceptionWithAltIsLoggedWithoutPlaceholderForTheException() {
    let logger = Arc::new(TestLogger::default());

    assert_eq!(
        "bar",
        render_with_alt(located("Invalid \"{exception}\"."), None, "/", &logger)
    );

    assert_logged(
        &logger,
        "Exception thrown when rendering the \"/\" fragment, using its \"alt\" URI instead (RuntimeException: Invalid \"{ exception }\". at inline_fragment_renderer_test.rs line 12)",
    );
}

#[test]
fn testRenderControllerReferenceExceptionWithAltIsLogged() {
    let logger = Arc::new(TestLogger::default());

    assert_eq!(
        "bar",
        render_with_alt(
            located("foo"),
            None,
            ControllerReference::new("main_controller", PhpArray::new(), PhpArray::new()),
            &logger
        )
    );

    assert_logged(
        &logger,
        "Exception thrown when rendering the \"main_controller\" fragment, using its \"alt\" URI instead (RuntimeException: foo at inline_fragment_renderer_test.rs line 12)",
    );
}

#[test]
fn testRenderExceptionIgnoreErrorsWithAltIsDispatchedButNotLogged() {
    let exception = runtime("foo");
    let request = create("/");
    let (dispatcher, events) = recording_dispatcher();
    let logger = Arc::new(TestLogger::default());

    let strategy = InlineFragmentRenderer::new(
        get_kernel_throwing_but_for_foo(exception.clone()),
        Some(dispatcher),
    )
    .with_logger(Some(logger.clone()));

    assert_eq!(
        "bar",
        content(
            &render(
                &strategy,
                "/",
                &request,
                &php_array! { "ignore_errors" => true, "alt" => "/foo" }
            )
            .unwrap()
        )
    );

    let events = events.lock().unwrap();
    assert_eq!(1, events.len());
    let (event_request, request_type, throwable) = &events[0];
    assert!(event_request.same(&request));
    assert_eq!(Some(SUB_REQUEST), *request_type);
    assert!(same(&exception, throwable));
    assert!(logger.0.lock().unwrap().is_empty());
}

/// `$this->createMock(ControllerResolverInterface::class)` returning
/// `$controller` once.
struct Resolver(Controller, AtomicUsize);

impl ControllerResolverInterface for Resolver {
    fn get_controller(&self, _: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        self.1.fetch_add(1, Ordering::SeqCst);
        Ok(Some(self.0.clone()))
    }
}

/// `new ArgumentResolver()` for controllers without parameters, and the
/// mock returning `[]`.
struct NoArguments;

impl ArgumentResolverInterface for NoArguments {
    fn get_arguments(
        &self,
        _: &RequestHandle,
        _: &Controller,
        _: &[Parameter],
    ) -> Result<Vec<Value>, Throwable> {
        Ok(Vec::new())
    }
}

fn buffer() -> OutputBuffer {
    OutputBuffer {
        flags: Some(
            PHP_OUTPUT_HANDLER_CLEANABLE
                | PHP_OUTPUT_HANDLER_FLUSHABLE
                | PHP_OUTPUT_HANDLER_REMOVABLE,
        ),
        del: None,
    }
}

#[test]
fn testExceptionInSubRequestsDoesNotMangleOutputBuffers() {
    set_globals(Globals::default());
    let controller_resolver = Arc::new(Resolver(
        Controller::new(|_| {
            with_output(|o| {
                o.buffers.push(buffer());
                o.calls.push(OutputCall::Echo(PhpString::from("bar")));
            });
            Err(runtime(""))
        }),
        AtomicUsize::new(0),
    ));

    let kernel = HttpKernel::new(
        Arc::new(EventDispatcher::new()),
        controller_resolver.clone(),
        Options {
            request_stack: Some(RequestStack::default()),
            argument_resolver: Arc::new(NoArguments),
            handle_all_throwables: false,
        },
    );
    let renderer = InlineFragmentRenderer::new(kernel, None);

    // simulate a main request with output buffering
    with_output(|o| {
        o.buffers.push(buffer());
        o.calls.push(OutputCall::Echo(PhpString::from("Foo")));
    });

    // simulate a sub-request with output buffering and an exception
    render(
        &renderer,
        "/",
        &create("/"),
        &php_array! { "ignore_errors" => true },
    )
    .unwrap();

    assert_eq!(1, controller_resolver.1.load(Ordering::SeqCst));
    with_output(|o| {
        assert_eq!(1, o.buffers.len());
        assert_eq!(
            vec![
                OutputCall::Echo(PhpString::from("Foo")),
                OutputCall::Echo(PhpString::from("bar")),
                OutputCall::ObEndClean,
            ],
            o.calls
        );
    });
}

#[test]
fn testLocaleAndFormatAreKeptInSubrequest() {
    let expected_sub_request = create("/");
    expected_sub_request.with_mut(|r| {
        r.attributes_mut().set("_format", Value::string("foo"));
        r.set_locale("fr");
    });
    forwarded(&expected_sub_request, x_forwarded_for_is_trusted());

    let kernel = get_kernel_expecting_request(expected_sub_request, -1);
    let strategy = InlineFragmentRenderer::new(kernel.clone(), None);

    let request = create("/");
    request.with_mut(|r| {
        r.attributes_mut().set("_format", Value::string("foo"));
        r.set_locale("fr");
    });
    render(&strategy, "/", &request, &PhpArray::new()).unwrap();
    assert_eq!(1, kernel.calls());
}

#[test]
fn testESIHeaderIsKeptInSubrequest() {
    let expected_sub_request = create("/");
    set(
        &expected_sub_request,
        &[("HTTP_SURROGATE_CAPABILITY", "abc=\"ESI/1.0\"")],
        &[("Surrogate-Capability", "abc=\"ESI/1.0\"")],
    );
    forwarded(&expected_sub_request, x_forwarded_for_is_trusted());

    let kernel =
        get_kernel_expecting_request(expected_sub_request, Request::get_trusted_header_set());
    let strategy = InlineFragmentRenderer::new(kernel.clone(), None);

    let request = create("/");
    set(
        &request,
        &[],
        &[("Surrogate-Capability", "abc=\"ESI/1.0\"")],
    );
    render(&strategy, "/", &request, &PhpArray::new()).unwrap();
    assert_eq!(1, kernel.calls());
}

#[test]
fn testESIHeaderIsKeptInSubrequestWithTrustedHeaderDisabled() {
    Request::set_trusted_proxies(Vec::<&str>::new(), Request::HEADER_FORWARDED).unwrap();

    testESIHeaderIsKeptInSubrequest();

    Request::set_trusted_proxies(Vec::<&str>::new(), -1).unwrap();
}

#[test]
fn testHeadersSetOnTheRequestAreKeptInSubrequest() {
    let expected_sub_request = create("/");
    set(
        &expected_sub_request,
        &[("HTTP_X_CUSTOM", "foo")],
        &[("X-Custom", "foo")],
    );
    forwarded(&expected_sub_request, x_forwarded_for_is_trusted());

    let kernel =
        get_kernel_expecting_request(expected_sub_request, Request::get_trusted_header_set());
    let strategy = InlineFragmentRenderer::new(kernel.clone(), None);

    let request = create("/");
    set(&request, &[], &[("X-Custom", "foo")]);
    render(&strategy, "/", &request, &PhpArray::new()).unwrap();
    assert_eq!(1, kernel.calls());
}

#[test]
fn testForwardedProtoSetOnTheRequestIsSeenBySubrequest() {
    Request::set_trusted_proxies(
        ["127.0.0.1"],
        Request::HEADER_X_FORWARDED_FOR | Request::HEADER_X_FORWARDED_PROTO,
    )
    .unwrap();

    let kernel = Kernel::new(|sub_request| {
        assert_eq!("https", sub_request.with_mut(|r| r.get_scheme().unwrap()));
        Ok(response("foo"))
    });

    let request = create("/");
    set(&request, &[], &[("X-Forwarded-Proto", "https")]);

    let result = render(
        &InlineFragmentRenderer::new(kernel.clone(), None),
        "/",
        &request,
        &PhpArray::new(),
    );
    Request::set_trusted_proxies(Vec::<&str>::new(), -1).unwrap();
    result.unwrap();
    assert_eq!(1, kernel.calls());
}

#[test]
fn testHeadersPossiblyResultingIn304AreNotAssignedToSubrequest() {
    let expected_sub_request = create("/");
    forwarded(&expected_sub_request, true);

    let kernel = get_kernel_expecting_request(expected_sub_request, -1);
    let strategy = InlineFragmentRenderer::new(kernel.clone(), None);
    let request = Handle::new(
        Request::create_with(
            "/",
            Create {
                method: Some(PhpString::from("GET")),
                server: php_array! {
                    "HTTP_IF_MODIFIED_SINCE" => "Fri, 01 Jan 2016 00:00:00 GMT",
                    "HTTP_IF_NONE_MATCH" => "*",
                },
                ..Create::default()
            },
        )
        .unwrap(),
    );
    render(&strategy, "/", &request, &PhpArray::new()).unwrap();
    assert_eq!(1, kernel.calls());
}

/// A stub of `UrlMatcherInterface` matching every path to `$match`.
struct UrlStub {
    context: Handle<RequestContext>,
    result: PhpArray,
}

impl UrlMatcherInterface for UrlStub {
    fn get_context(&self) -> Handle<RequestContext> {
        self.context.clone()
    }

    fn match_path(&self, _: &[u8]) -> Result<PhpArray, Throwable> {
        Ok(self.result.clone())
    }
}

/// `new ControllerResolver()` for `_controller` closures, which the
/// request names.
#[derive(Default)]
struct ClosureResolver(Mutex<HashMap<Vec<u8>, Controller>>);

impl ClosureResolver {
    fn register(&self, name: &str, controller: Controller) {
        self.0
            .lock()
            .unwrap()
            .insert(name.as_bytes().to_vec(), controller);
    }
}

impl ControllerResolverInterface for ClosureResolver {
    fn get_controller(&self, request: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        let name = request.with(|r| r.attributes().get("_controller", Value::Null));
        let Value::String(name) = name else {
            return Ok(None);
        };
        Ok(self.0.lock().unwrap().get(name.as_bytes()).cloned())
    }
}

/// The routing-context tests: a kernel with a `RouterListener` over a
/// matcher answering `result`, and the main request's controller, which
/// renders `/fragment` and answers the context's scheme and host.
fn routing_context_test(result: PhpArray, listen: impl FnOnce(&EventDispatcher)) {
    let context = Handle::new(RequestContext::default());
    let matcher = Arc::new(UrlStub {
        context: context.clone(),
        result,
    });

    let request_stack = RequestStack::default();
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::new(
            RouterListener::new(
                Matcher::Url(matcher),
                request_stack.clone(),
                RouterOptions {
                    context: Some(context.clone()),
                    ..RouterOptions::default()
                },
            )
            .unwrap(),
        ))
        .unwrap();
    listen(&dispatcher);
    let resolver = Arc::new(ClosureResolver::default());
    resolver.register(
        "fragment",
        Controller::new(|_| Ok(ControllerResult::Response(response("fragment")))),
    );
    let kernel: Arc<HttpKernel> = HttpKernel::new(
        dispatcher,
        resolver.clone(),
        Options {
            request_stack: Some(request_stack),
            argument_resolver: Arc::new(NoArguments),
            handle_all_throwables: false,
        },
    );
    let kernel_ref: KernelRef = kernel.clone();
    let renderer = InlineFragmentRenderer::new(kernel_ref, None);

    let request = Handle::new(
        Request::create_with(
            "http://example.com/",
            Create {
                method: Some(PhpString::from("GET")),
                server: php_array! {
                    "REMOTE_ADDR" => "127.0.0.1",
                    "HTTP_X_FORWARDED_HOST" => "evil.example",
                    "HTTP_X_FORWARDED_PROTO" => "https",
                },
                ..Create::default()
            },
        )
        .unwrap(),
    );
    let main_request = request.clone();
    resolver.register(
        "main",
        Controller::new(move |_| {
            renderer.render("/fragment".into(), &main_request, &PhpArray::new())?;

            let body = context.with(|c| {
                format!(
                    "{}://{}",
                    c.scheme().to_string_lossy(),
                    c.host().to_string_lossy()
                )
            });
            Ok(ControllerResult::Response(response(&body)))
        }),
    );
    request.with_mut(|r| r.attributes_mut().set("_controller", Value::string("main")));

    assert_eq!(
        "http://example.com",
        content(
            &kernel
                .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
                .unwrap()
        )
    );
}

#[test]
fn testRoutingContextOfTheParentIgnoresUntrustedHeadersAfterSubRequest() {
    routing_context_test(php_array! { "_controller" => "fragment" }, |_| {});
}

#[test]
fn testRoutingContextOfTheParentIgnoresUntrustedHeadersAfterSubRequestAnsweredBeforeRouting() {
    routing_context_test(PhpArray::new(), |dispatcher| {
        dispatcher
            .add_listener(
                KernelEvents::REQUEST,
                Listener::closure(|event, _, _| {
                    let event = event
                        .downcast_mut::<RequestEvent>()
                        .ok_or("unexpected event type")?;
                    if !event.is_main_request() {
                        event.set_response(response("fragment"));
                    }
                    Ok(())
                }),
                64,
            )
            .unwrap();
    });
}

/// The expected sub-request of the trusted-proxy tests.
fn esi_sub_request() -> RequestHandle {
    let expected_sub_request = create("/");
    set(
        &expected_sub_request,
        &[
            ("HTTP_SURROGATE_CAPABILITY", "abc=\"ESI/1.0\""),
            ("REMOTE_ADDR", "127.0.0.1"),
        ],
        &[("Surrogate-Capability", "abc=\"ESI/1.0\"")],
    );
    forwarded(&expected_sub_request, true);
    expected_sub_request
}

#[test]
fn testFirstTrustedProxyIsSetAsRemote() {
    Request::set_trusted_proxies(["1.1.1.1"], -1).unwrap();

    let kernel = get_kernel_expecting_request(esi_sub_request(), -1);
    let strategy = InlineFragmentRenderer::new(kernel.clone(), None);

    let request = create("/");
    set(
        &request,
        &[],
        &[("Surrogate-Capability", "abc=\"ESI/1.0\"")],
    );
    render(&strategy, "/", &request, &PhpArray::new()).unwrap();
    assert_eq!(1, kernel.calls());

    Request::set_trusted_proxies(Vec::<&str>::new(), -1).unwrap();
}

#[test]
fn testIpAddressOfRangedTrustedProxyIsSetAsRemote() {
    let expected_sub_request = esi_sub_request();

    Request::set_trusted_proxies(["1.1.1.1/24"], -1).unwrap();

    let kernel = get_kernel_expecting_request(expected_sub_request, -1);
    let strategy = InlineFragmentRenderer::new(kernel.clone(), None);

    let request = create("/");
    set(
        &request,
        &[],
        &[("Surrogate-Capability", "abc=\"ESI/1.0\"")],
    );
    render(&strategy, "/", &request, &PhpArray::new()).unwrap();
    assert_eq!(1, kernel.calls());

    Request::set_trusted_proxies(Vec::<&str>::new(), -1).unwrap();
}

#[test]
fn testStatelessAttributeIsForwardedByDefault() {
    let request = create("/");
    request.with_mut(|r| r.attributes_mut().set("_stateless", Value::Bool(true)));

    let kernel = Kernel::new(|sub_request| {
        assert!(sub_request.with(|r| r.attributes().get("_stateless", Value::Null).is_truthy()));
        Ok(Handle::new(Response::default()))
    });
    let strategy = InlineFragmentRenderer::new(kernel.clone(), None);
    render(&strategy, "/", &request, &PhpArray::new()).unwrap();
    assert_eq!(1, kernel.calls());
}

#[test]
fn testStatelessAttributeCanBeDisabled() {
    let request = create("/");
    request.with_mut(|r| r.attributes_mut().set("_stateless", Value::Bool(true)));

    let kernel = Kernel::new(|sub_request| {
        assert!(!sub_request.with(|r| r.attributes().get("_stateless", Value::Null).is_truthy()));
        Ok(Handle::new(Response::default()))
    });
    let strategy = InlineFragmentRenderer::new(kernel.clone(), None);
    render(
        &strategy,
        ControllerReference::new(
            "main_controller",
            php_array! { "_stateless" => false },
            PhpArray::new(),
        ),
        &request,
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(1, kernel.calls());
}

#[test]
fn testSubRequestDoesNotReadTheBodyOfTheMainRequest() {
    let kernel = Kernel::new(|sub_request| {
        assert_eq!(
            "",
            body_read_with_input(sub_request, "{\"foo\":\"bar\"}"),
            "a null content would be read from php://input, which holds the body of the main request"
        );
        Ok(response("foo"))
    });
    let request = create_with(
        "/",
        "POST",
        &[("CONTENT_TYPE", "application/json")],
        Some("{\"foo\":\"bar\"}"),
    );

    let strategy = InlineFragmentRenderer::new(kernel.clone(), None);
    render(&strategy, "/", &request, &PhpArray::new()).unwrap();
    assert_eq!(1, kernel.calls());
}
