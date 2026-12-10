//! Port of Symfony\Component\HttpKernel\EventListener\DebugHandlersListener.php:
//! configures the error handler on the first console command or main
//! request.
//!
//! PHP's `ErrorHandler` is the exception handler that PHP calls for an
//! uncaught exception (`set_exception_handler()`). Rust has no such
//! handler, and symfony/error-handler is not ported, so no handler is
//! ever an `ErrorHandler`: `configure()` keeps upstream's state (the
//! first call, the web mode) and makes the exception handler as
//! upstream does, but has no handler to give it to, as in PHP without
//! an `ErrorHandler`. A kernel event is one of this crate's events, and
//! a console event one whose class is in `Symfony\Component\Console\Event`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/DebugHandlersListener.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php_value::Value;
use php_value::array::Key;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};

use crate::event::{
    ControllerArgumentsEvent, ControllerEvent, ExceptionEvent, FinishRequestEvent, RequestEvent,
    ResponseEvent, TerminateEvent, ViewEvent,
};
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\DebugHandlersListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\DebugHandlersListener";

/// `ConsoleEvents::COMMAND`.
const CONSOLE_COMMAND: &str = "console.command";

/// The namespace of the console events (`$event instanceof
/// ConsoleEvent`).
const CONSOLE_EVENT_NAMESPACE: &str = "Symfony\\Component\\Console\\Event\\";

/// `DebugHandlersListener`.
#[derive(Debug)]
pub struct DebugHandlersListener {
    /// `$this->exceptionHandler !== null` (the handler itself has no
    /// use: there is no `ErrorHandler` to give it to).
    exception_handler: AtomicBool,
    web_mode: bool,
    first_call: AtomicBool,
    has_terminated_with_exception: AtomicBool,
}

/// `$event->isMainRequest()` of a kernel event; `None` for any other
/// event (`!$event instanceof KernelEvent`).
fn main_request(event: &dyn EventObject) -> Option<bool> {
    if let Some(e) = event.downcast_ref::<RequestEvent>() {
        return Some(e.is_main_request());
    }
    if let Some(e) = event.downcast_ref::<ResponseEvent>() {
        return Some(e.is_main_request());
    }
    if let Some(e) = event.downcast_ref::<FinishRequestEvent>() {
        return Some(e.is_main_request());
    }
    if let Some(e) = event.downcast_ref::<TerminateEvent>() {
        return Some(e.is_main_request());
    }
    if let Some(e) = event.downcast_ref::<ViewEvent>() {
        return Some(e.is_main_request());
    }
    if let Some(e) = event.downcast_ref::<ExceptionEvent>() {
        return Some(e.is_main_request());
    }
    if let Some(e) = event.downcast_ref::<ControllerEvent>() {
        return Some(e.is_main_request());
    }
    event
        .downcast_ref::<ControllerArgumentsEvent>()
        .map(ControllerArgumentsEvent::is_main_request)
}

impl DebugHandlersListener {
    /// `new DebugHandlersListener($exceptionHandler, $webMode)`; a
    /// `null` web mode is PHP's CLI SAPI: `false`.
    pub fn new(has_exception_handler: bool, web_mode: Option<bool>) -> Self {
        Self {
            exception_handler: AtomicBool::new(has_exception_handler),
            web_mode: web_mode.unwrap_or(false),
            first_call: AtomicBool::new(true),
            has_terminated_with_exception: AtomicBool::new(false),
        }
    }

    /// `configure($event)`: configures the error handler.
    pub fn configure(&self, event: Option<&dyn EventObject>) {
        let is_console_event =
            event.is_some_and(|e| e.class().starts_with(CONSOLE_EVENT_NAMESPACE));
        if is_console_event && self.web_mode {
            return;
        }
        let skip = match event.and_then(main_request) {
            None => !self.first_call.load(Ordering::SeqCst),
            Some(is_main_request) => !is_main_request,
        };
        if skip {
            return;
        }
        self.first_call.store(false, Ordering::SeqCst);
        self.has_terminated_with_exception
            .store(false, Ordering::SeqCst);

        // Without an exception handler, upstream makes one that renders
        // the throwable through the kernel or the console application.
        // Either goes to the ErrorHandler that handles PHP's uncaught
        // exceptions; there is none, and the handler is dropped.
        self.exception_handler.store(false, Ordering::SeqCst);
    }

    /// Whether `configure()` has not run yet.
    pub fn is_first_call(&self) -> bool {
        self.first_call.load(Ordering::SeqCst)
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::REQUEST,
                Subscription::Prioritized("configure", 2048),
            ),
            (
                CONSOLE_COMMAND,
                Subscription::Prioritized("configure", 2048),
            ),
        ]
    }
}

impl Callable for DebugHandlersListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "configure" => {
                self.configure(Some(event));
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for DebugHandlersListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}

/// Declares to `registry` the class with its constructor (`new
/// DebugHandlersListener($exceptionHandler, $webMode)`), which gives the
/// listener as a PHP object.
pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_implementation(
        ClassMetadata::class(CLASS)
            .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
            .with_constructor(|arguments| {
                let argument = |position: i64, name: &str| {
                    arguments
                        .get(&Key::Int(position))
                        .or_else(|| arguments.get(&Key::from(name)))
                        .cloned()
                        .unwrap_or(Value::Null)
                };
                let has_exception_handler = !argument(0, "exceptionHandler").is_null();
                let web_mode = match argument(1, "webMode") {
                    Value::Null => None,
                    value => Some(value.is_truthy()),
                };
                let listener = DebugHandlersListener::new(has_exception_handler, web_mode);
                Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
            }),
    );
}

/// `EventSubscriberInterface::class`.
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";
