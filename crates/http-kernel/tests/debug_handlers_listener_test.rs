//! Port of DebugHandlersListenerTest.php.
//!
//! PHP's `set_error_handler()` and `set_exception_handler()` are those of
//! symfony-error-handler's engine (per thread; each test runs in its own
//! thread). `testConsoleEvent` mocks the `Application` to see that
//! `renderThrowable()` runs: here the application is a real one, and the
//! test reads what it rendered to the output's error output. The event is
//! a `ConsoleCommandEvent` (the one dispatched as `console.command`; a
//! bare `ConsoleEvent` is no event object in Rust).
//!
//! A Rust `ErrorHandler` has no subclasses: that the loggers are disabled
//! once per error handler is seen by a logger set between two calls,
//! which stays.
//!
//! Upstream: symfony/http-kernel Tests/EventListener/DebugHandlersListenerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::value::{Handle, Thrown};
use php2rs_rustfony_http_kernel::argument_resolver::ArgumentResolver;
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::controller_resolver::{ClassRegistry, ControllerResolver};
use php2rs_rustfony_http_kernel::debug_handlers_listener::{DebugHandlersListener, WebMode};
use php2rs_rustfony_http_kernel::event::{KernelEvent, RequestEvent};
use php2rs_rustfony_http_kernel::exception::Throwable;
use php2rs_rustfony_http_kernel::http_kernel::{
    HttpKernel, HttpKernelInterface, KernelEvents, KernelRef, Options,
};
use psr_log::{LogLevel, NullLogger};
use symfony_console::application::{Application, SharedCommand};
use symfony_console::command::command::Command;
use symfony_console::console_events;
use symfony_console::event::console_command_event::ConsoleCommandEvent;
use symfony_console::event::console_event::ConsoleEvent;
use symfony_console::event::event_output::EventOutput;
use symfony_console::input::input::Input;
use symfony_console::output::output::VERBOSITY_NORMAL;
use symfony_console::output::shared_output::SharedOutputRef;
use symfony_console::output::test_output::TestOutput;
use symfony_error_handler::engine::{
    self, E_ALL, E_ERROR, ExceptionCallable, restore_error_handler, restore_exception_handler,
    set_error_handler, set_exception_handler,
};
use symfony_error_handler::error_handler::{
    ErrorHandler, ExceptionHandler, Levels, Logger, LoggerSpec,
};
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as _, EventDispatcher, EventDispatcherInterface as _,
    EventObject, Listener,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

/// `$this->createStub(HttpKernelInterface::class)`: no
/// `terminateWithException()`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// `$eHandler->setExceptionHandler('var_dump')`: the handler it had.
fn take_exception_handler(handler: &Arc<ErrorHandler>) -> Option<ExceptionHandler> {
    handler.set_exception_handler(Some(ExceptionHandler::Callable(
        ExceptionCallable::function("var_dump"),
    )))
}

/// `static fn () => null`.
fn user_handler() -> ExceptionCallable {
    ExceptionCallable::closure(Arc::new(|_| Ok(())))
}

#[test]
fn testConfigure() {
    let user_handler = user_handler();
    let listener = DebugHandlersListener::new(Some(user_handler.clone()), None);
    let e_handler = ErrorHandler::new(None, false);

    set_error_handler(Some(e_handler.handle_error_callable()), E_ALL);
    set_exception_handler(Some(e_handler.handle_exception_callable()));
    let result = listener.configure(None);
    restore_exception_handler();
    restore_error_handler();
    result.unwrap();

    assert_eq!(
        Some(ExceptionHandler::Callable(user_handler)),
        take_exception_handler(&e_handler)
    );
}

#[test]
fn testConfigureForHttpKernelWithNoTerminateWithException() {
    let listener = DebugHandlersListener::new(None, None);
    let e_handler = ErrorHandler::new(None, false);
    let event = KernelEvent::new(
        Arc::new(StubKernel),
        Handle::new(Request::create("/").unwrap()),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );

    let h = set_exception_handler(Some(e_handler.handle_exception_callable()));
    let result = listener.configure(Some(&event));
    restore_exception_handler();
    result.unwrap();

    assert!(h.is_none());
}

/// `$this->createStub(HttpKernel::class)`.
fn http_kernel() -> KernelRef {
    HttpKernel::new(
        Arc::new(EventDispatcher::new()),
        Arc::new(ControllerResolver::new(
            Arc::new(ClassRegistry::new()),
            None,
        )),
        Options {
            request_stack: None,
            argument_resolver: Arc::new(ArgumentResolver::default()),
            handle_all_throwables: false,
        },
    )
}

fn main_event(kernel: KernelRef, request: RequestHandle) -> KernelEvent {
    KernelEvent::new(
        kernel,
        request,
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    )
}

fn create_request() -> RequestHandle {
    Handle::new(Request::create("/").unwrap())
}

/// Configures `listener` while `handler` is PHP's exception handler.
fn configure(listener: &DebugHandlersListener, handler: &Arc<ErrorHandler>, event: &KernelEvent) {
    set_exception_handler(Some(handler.handle_exception_callable()));
    let result = listener.configure(Some(event));
    restore_exception_handler();
    result.unwrap();
}

/// `$eHandler->setLoggers([])[\E_ERROR][0]`: whether there is a logger.
fn logs_errors(handler: &Arc<ErrorHandler>) -> bool {
    handler
        .set_loggers(Vec::new())
        .unwrap()
        .iter()
        .find(|entry| entry.r#type == E_ERROR)
        .unwrap()
        .logger
        .is_some()
}

#[test]
fn testUncaughtExceptionLoggersAreDisabledOncePerErrorHandler() {
    let listener = DebugHandlersListener::new(None, None);
    let event = main_event(http_kernel(), create_request());
    let logger: Logger = Arc::new(NullLogger);
    let with_logger = || {
        let handler = ErrorHandler::new(None, false);
        handler
            .set_default_logger(&logger, Levels::Mask(E_ALL), false)
            .unwrap();
        handler
    };
    let e_handler = with_logger();
    let other_handler = with_logger();
    assert!(logs_errors(&e_handler));

    configure(&listener, &e_handler, &event);
    assert!(!logs_errors(&e_handler));

    let spec = LoggerSpec {
        logger: Some(logger.clone()),
        level: Some(LogLevel::Critical),
    };
    e_handler.set_loggers(vec![(E_ERROR, spec)]).unwrap();
    configure(&listener, &e_handler, &event);
    assert!(logs_errors(&e_handler));

    configure(&listener, &other_handler, &event);
    assert!(!logs_errors(&other_handler));
}

#[test]
fn testResetRestoresTheExceptionHandlerReplacedForTheMainRequest() {
    let listener = DebugHandlersListener::new(None, None);
    let kernel = http_kernel();
    let request = create_request();
    let request_ref = request.downgrade();
    let e_handler = ErrorHandler::new(None, false);
    let previous = ExceptionHandler::Callable(user_handler());
    e_handler.set_exception_handler(Some(previous.clone()));
    let get_exception_handler = || {
        let handler = e_handler.set_exception_handler(None);
        e_handler.set_exception_handler(handler.clone());
        handler
    };

    configure(
        &listener,
        &e_handler,
        &main_event(kernel.clone(), create_request()),
    );
    configure(&listener, &e_handler, &main_event(kernel, request));

    assert_ne!(Some(previous.clone()), get_exception_handler());
    assert!(request_ref.upgrade().is_some());

    listener.reset();

    assert_eq!(Some(previous), get_exception_handler());
    assert!(request_ref.upgrade().is_none());
}

#[test]
fn testResetKeepsAnExceptionHandlerSetAfterConfiguring() {
    let listener = DebugHandlersListener::new(None, None);
    let e_handler = ErrorHandler::new(None, false);

    configure(
        &listener,
        &e_handler,
        &main_event(http_kernel(), create_request()),
    );

    let user_handler = ExceptionHandler::Callable(user_handler());
    e_handler.set_exception_handler(Some(user_handler.clone()));
    listener.reset();

    assert_eq!(Some(user_handler), e_handler.set_exception_handler(None));
}

#[test]
fn testConsoleEvent() {
    let dispatcher = EventDispatcher::new();
    let listener = Arc::new(DebugHandlersListener::new(None, None));
    let app = Application::new("UNKNOWN", "UNKNOWN");
    let mut command = Command::new(Some("testConsoleEvent"), None).unwrap();
    command.set_application(Some(app.handle().clone()));
    let output = Arc::new(Mutex::new(TestOutput::new(false, VERBOSITY_NORMAL, None)));
    let shared: SharedOutputRef = output.clone();
    let mut event = ConsoleCommandEvent::new(ConsoleEvent::new(
        Some(SharedCommand::new(command)),
        Input::argv(&[], None).unwrap(),
        EventOutput::shared(shared),
    ));

    dispatcher.add_subscriber(listener).unwrap();

    let listeners: Vec<(String, Vec<&str>)> = dispatcher
        .get_listeners_with_priority()
        .into_iter()
        .map(|(name, listeners)| {
            let methods = listeners
                .into_iter()
                .map(|(listener, _)| match listener {
                    Listener::Method(_, method) => method,
                    _ => "",
                })
                .collect();
            (name, methods)
        })
        .collect();
    assert_eq!(
        vec![
            (KernelEvents::REQUEST.to_owned(), vec!["configure"]),
            (console_events::COMMAND.to_owned(), vec!["configure"]),
        ],
        listeners
    );

    let e_handler = ErrorHandler::new(None, false);
    set_error_handler(Some(e_handler.handle_error_callable()), E_ALL);
    set_exception_handler(Some(e_handler.handle_exception_callable()));
    let result = dispatcher.dispatch(&mut event, Some(console_events::COMMAND));
    restore_exception_handler();
    restore_error_handler();
    result.unwrap();

    let Some(ExceptionHandler::Callable(x_handler)) = take_exception_handler(&e_handler) else {
        panic!("the exception handler is not a callable");
    };
    // `assertInstanceOf(\Closure::class, $xHandler)`.
    assert_eq!(None, x_handler.method_name());
    assert_ne!(ExceptionCallable::function("var_dump"), x_handler);

    assert_eq!("", output.lock().unwrap().get_error_output_contents());
    (x_handler.call())(Thrown::new("Exception", "", 0)).unwrap();
    assert_ne!("", output.lock().unwrap().get_error_output_contents());
    assert!(engine::get_error_handler().is_none());
}

#[test]
fn testReplaceExistingExceptionHandler() {
    let user_handler = user_handler();
    let listener = DebugHandlersListener::new(Some(user_handler.clone()), None);
    let e_handler = ErrorHandler::new(None, false);
    take_exception_handler(&e_handler);

    set_exception_handler(Some(e_handler.handle_exception_callable()));
    let result = listener.configure(None);
    restore_exception_handler();
    result.unwrap();

    assert_eq!(
        Some(ExceptionHandler::Callable(user_handler)),
        take_exception_handler(&e_handler)
    );
}

/// `createConsoleEvent()`, with the application that must stay alive.
fn create_console_event() -> (Application, ConsoleCommandEvent) {
    let app = Application::new("UNKNOWN", "UNKNOWN");
    let mut command = Command::new(Some("test"), None).unwrap();
    command.set_application(Some(app.handle().clone()));
    let output: SharedOutputRef =
        Arc::new(Mutex::new(TestOutput::new(false, VERBOSITY_NORMAL, None)));
    let event = ConsoleCommandEvent::new(ConsoleEvent::new(
        Some(SharedCommand::new(command)),
        Input::argv(&[], None).unwrap(),
        EventOutput::shared(output),
    ));
    (app, event)
}

/// `configureWithErrorHandler($listener, $event)`.
fn configure_with_error_handler(
    listener: &DebugHandlersListener,
    event: &dyn EventObject,
) -> Arc<ErrorHandler> {
    let e_handler = ErrorHandler::new(None, false);
    set_error_handler(Some(e_handler.handle_error_callable()), E_ALL);
    set_exception_handler(Some(e_handler.handle_exception_callable()));
    let result = listener.configure(Some(event));
    restore_exception_handler();
    restore_error_handler();
    result.unwrap();
    e_handler
}

#[test]
fn testConsoleEventIsIgnoredInWebMode() {
    let listener = DebugHandlersListener::new(None, Some(true.into()));

    let (_app, event) = create_console_event();
    let e_handler = configure_with_error_handler(&listener, &event);

    assert_eq!(None, take_exception_handler(&e_handler));
}

#[test]
fn testWebModeClosureIsOnlyCalledForConsoleEvents() {
    let calls = Arc::new(AtomicUsize::new(0));
    let web_mode = {
        let calls = calls.clone();
        WebMode::Closure(Arc::new(move || {
            calls.fetch_add(1, Ordering::SeqCst);
            Ok(true)
        }))
    };
    let listener = DebugHandlersListener::new(None, Some(web_mode));

    configure_with_error_handler(
        &listener,
        &main_event(Arc::new(StubKernel), create_request()),
    );
    assert_eq!(0, calls.load(Ordering::SeqCst));

    let (_app, event) = create_console_event();
    let e_handler = configure_with_error_handler(&listener, &event);
    assert_eq!(1, calls.load(Ordering::SeqCst));
    assert_eq!(None, take_exception_handler(&e_handler));
}

#[test]
fn testConsoleEventIsHandledWhenWebModeClosureReturnsFalse() {
    let listener = DebugHandlersListener::new(None, Some(WebMode::Closure(Arc::new(|| Ok(false)))));

    let (_app, event) = create_console_event();
    let e_handler = configure_with_error_handler(&listener, &event);

    let Some(ExceptionHandler::Callable(handler)) = take_exception_handler(&e_handler) else {
        panic!("the exception handler is not a callable");
    };
    // `assertInstanceOf(\Closure::class, ...)`.
    assert_eq!(None, handler.method_name());
}

/// A kernel whose dispatcher has the listener, after a main request in this
/// thread, whose error handler is `handler`.
fn kernel_after_a_request(handler: &Arc<ErrorHandler>) -> Weak<dyn HttpKernelInterface> {
    let dispatcher = Arc::new(EventDispatcher::new());
    let resolver = ControllerResolver::new(Arc::new(ClassRegistry::new()), None);
    let options = Options {
        request_stack: None,
        argument_resolver: Arc::new(ArgumentResolver::default()),
        handle_all_throwables: false,
    };
    set_exception_handler(Some(handler.handle_exception_callable()));
    let listener = Arc::new(DebugHandlersListener::new(None, None));
    dispatcher.add_subscriber(listener).unwrap();
    let kernel: KernelRef = HttpKernel::new(dispatcher.clone(), Arc::new(resolver), options);
    let mut event = RequestEvent::new(
        Arc::clone(&kernel),
        create_request(),
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );
    let sent = dispatcher.dispatch(&mut event, Some(KernelEvents::REQUEST));
    restore_exception_handler();
    sent.unwrap();
    Arc::downgrade(&kernel)
}

/// PHP frees the circle of the kernel, its listener and the error handler. A
/// server makes a kernel for each request.
#[test]
fn a_kernel_is_freed_with_the_error_handler() {
    let handler = ErrorHandler::new(None, false);
    let kernel = kernel_after_a_request(&handler);
    drop(handler);
    assert_eq!(kernel.strong_count(), 0);
}

/// The error handler needs the kernel for a later exception.
#[test]
fn the_error_handler_keeps_the_kernel() {
    let handler = ErrorHandler::new(None, false);
    let kernel = kernel_after_a_request(&handler);
    assert_eq!(kernel.strong_count(), 1);
}
