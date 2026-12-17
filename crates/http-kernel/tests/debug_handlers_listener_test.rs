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
//! Upstream: symfony/http-kernel Tests/EventListener/DebugHandlersListenerTest.php

use std::sync::{Arc, Mutex};

use php_value::{Handle, Thrown};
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
    self, E_ALL, ExceptionCallable, restore_error_handler, restore_exception_handler,
    set_error_handler, set_exception_handler,
};
use symfony_error_handler::error_handler::{ErrorHandler, ExceptionHandler};
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as _, EventDispatcher, EventDispatcherInterface as _,
    Listener,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::debug_handlers_listener::DebugHandlersListener;
use symfony_http_kernel::event::KernelEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelEvents};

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
