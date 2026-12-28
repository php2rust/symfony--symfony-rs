//! Port of Symfony\Bridge\Monolog\Tests\Handler\FirePHPHandlerTest.php
//!
//! The handler's `self::$sendHeaders` and Monolog's message index are
//! process-wide, as PHP's static properties are: the tests run one at a
//! time and start from fresh statics, as the first test of a PHP process
//! does. `createHandler()`'s stub of `isWebRequest()` is the constructor's
//! `is_web_request`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Handler/FirePHPHandlerTest.php

#![expect(
    clippy::used_underscore_binding,
    reason = "rstest passes the serial guard fixture by name"
)]

use std::sync::{Arc, Mutex, MutexGuard};

use monolog::{Level, Logger, SharedHandler};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, php_array};
use php2rs_rustfony_monolog_bridge::handler::FirePHPHandler;
use rstest::{fixture, rstest};
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface, EventDispatcher, EventDispatcherInterface, Listener,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::ResponseEvent;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};

use crate::stub_kernel::StubKernel;

static SERIAL: Mutex<()> = Mutex::new(());

/// One test at a time, with fresh static properties.
#[fixture]
fn serial() -> MutexGuard<'static, ()> {
    let guard = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    FirePHPHandler::reset_static();
    guard
}

/// `createHandler()`.
fn create_handler() -> Arc<FirePHPHandler> {
    Arc::new(FirePHPHandler::new(Level::Debug, true, true).unwrap())
}

/// `new Logger('my_logger', [$handler])`.
fn logger(handler: &Arc<FirePHPHandler>) -> Logger {
    Logger::with(
        "my_logger",
        vec![Arc::clone(handler) as SharedHandler],
        Vec::new(),
        None,
        None,
    )
}

/// A request with a `User-Agent` header.
fn request_with_agent(agent: &str) -> RequestHandle {
    let mut request = Request::default();
    request
        .headers_mut()
        .set(b"User-Agent", agent, true)
        .unwrap();
    RequestHandle::new(request)
}

/// `dispatchResponseEvent($handler, $request)`.
fn dispatch_response_event(
    handler: &Arc<FirePHPHandler>,
    request: RequestHandle,
) -> ResponseHandle {
    let dispatcher = EventDispatcher::new();
    let listener = Arc::clone(handler);
    dispatcher
        .add_listener(
            KernelEvents::RESPONSE,
            Listener::closure(move |event, _, _| {
                listener.on_kernel_response(event.downcast_ref::<ResponseEvent>().unwrap());
                Ok(())
            }),
            0,
        )
        .unwrap();
    let mut event = ResponseEvent::new(
        Arc::new(StubKernel),
        request,
        <dyn HttpKernelInterface>::MAIN_REQUEST,
        ResponseHandle::new(Response::default()),
        None,
    );
    dispatcher
        .dispatch(&mut event, Some(KernelEvents::RESPONSE))
        .unwrap();
    event.get_response().clone()
}

/// The response's `x-wf-1-1-1*` headers.
fn wildfire_headers(response: &ResponseHandle) -> PhpArray {
    response.with(|response| {
        let mut headers = PhpArray::new();
        for (key, values) in response.headers().all().iter() {
            if let Key::Str(name) = key
                && name.as_bytes().starts_with(b"x-wf-1-1-1")
            {
                headers.insert(
                    key.clone(),
                    PhpArray::list(values.iter().flatten().cloned().map(Into::into)).into(),
                );
            }
        }
        headers
    })
}

#[rstest]
fn testLogHandling(_serial: MutexGuard<'static, ()>) {
    let handler = create_handler();
    let logger = logger(&handler);

    logger
        .add_record(
            Level::Warning,
            "This does not look right.",
            PhpArray::new(),
            None,
        )
        .unwrap();

    let response =
        dispatch_response_event(&handler, request_with_agent("Mozilla/5.0 (FirePHP/1.0)"));

    logger
        .add_record(Level::Error, "Something went wrong.", PhpArray::new(), None)
        .unwrap();

    assert_eq!(
        php_array![
            "x-wf-1-1-1-1" => php_array![PhpString::from(r#"85|[{"Type":"WARN","File":"","Line":"","Label":"my_logger"},"This does not look right."]|"#)],
            "x-wf-1-1-1-2" => php_array![PhpString::from(r#"82|[{"Type":"ERROR","File":"","Line":"","Label":"my_logger"},"Something went wrong."]|"#)],
        ],
        wildfire_headers(&response)
    );
}

#[rstest]
fn testEmptyLog(_serial: MutexGuard<'static, ()>) {
    let handler = create_handler();

    let response =
        dispatch_response_event(&handler, request_with_agent("Mozilla/5.0 (FirePHP/1.0)"));

    assert_eq!(PhpArray::new(), wildfire_headers(&response));
}

#[rstest]
fn testNoFirePhpClient(_serial: MutexGuard<'static, ()>) {
    let handler = create_handler();
    let logger = logger(&handler);

    logger
        .add_record(
            Level::Warning,
            "This does not look right.",
            PhpArray::new(),
            None,
        )
        .unwrap();

    let response = dispatch_response_event(&handler, request_with_agent("Mozilla/5.0"));

    logger
        .add_record(Level::Error, "Something went wrong.", PhpArray::new(), None)
        .unwrap();

    assert_eq!(PhpArray::new(), wildfire_headers(&response));
}

#[rstest]
fn testOnKernelResponseShouldNotTriggerDeprecation(_serial: MutexGuard<'static, ()>) {
    let handler = create_handler();
    let mut request = Request::create("/").unwrap();
    request.headers_mut().remove("User-Agent");

    // No PHP deprecation: a missing User-Agent is read as ''.
    let response = dispatch_response_event(&handler, RequestHandle::new(request));

    assert_eq!(PhpArray::new(), wildfire_headers(&response));
}
