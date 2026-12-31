//! Port of Symfony\Component\HttpKernel\EventListener\DebugHandlersListener.php:
//! configures the error handler on the first console command or main
//! request.
//!
//! PHP's exception handler (`set_exception_handler()`) is the one of
//! symfony-error-handler's engine, per thread: the listener reads it
//! there, and when it is an `ErrorHandler`'s `handleException`, gives
//! that `ErrorHandler` the exception handler. A kernel event is one of
//! this crate's events, and a console event one of console's event
//! types (a bare `ConsoleEvent` is not dispatched in Rust). The kernel's
//! `terminateWithException()` is the one of [`HttpKernel`]
//! ([`HttpKernelInterface::as_http_kernel`]).
//!
//! The console output: PHP keeps the event's output object. A Rust event
//! holds the caller's output only when it was made with
//! `EventOutput::shared()`; otherwise the throwable is rendered to a new
//! `ConsoleOutput`'s error output (stderr), with the event output's
//! verbosity and decoration, which is where a `ConsoleOutput`'s error
//! output writes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/DebugHandlersListener.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_console::application::ApplicationHandle;
use symfony_console::event::console_alarm_event::ConsoleAlarmEvent;
use symfony_console::event::console_command_event::ConsoleCommandEvent;
use symfony_console::event::console_error_event::ConsoleErrorEvent;
use symfony_console::event::console_event::ConsoleEvent;
use symfony_console::event::console_signal_event::ConsoleSignalEvent;
use symfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use symfony_console::exception::ConsoleError;
use symfony_console::output::console_output::ConsoleOutput;
use symfony_console::output::output::OutputInterface;
use symfony_console::output::shared_output::SharedOutputRef;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_error_handler::engine::{
    self, E_COMPILE_ERROR, E_CORE_ERROR, E_ERROR, E_PARSE, E_RECOVERABLE_ERROR, E_USER_ERROR,
    ExceptionCallable, ExceptionFn, WeakCallable,
};
use symfony_error_handler::error_handler::{ErrorHandler, ExceptionHandler, LoggerSpec};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request_stack::RequestHandle;

use crate::event::{
    ControllerArgumentsEvent, ControllerEvent, ExceptionEvent, FinishRequestEvent, KernelEvent,
    RequestEvent, ResponseEvent, TerminateEvent, ViewEvent,
};
use crate::exception::{Throwable, to_thrown};
use crate::http_kernel::{KernelEvents, KernelRef};
use crate::throwable_object::ThrowableObject;

/// `Symfony\Component\HttpKernel\EventListener\DebugHandlersListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\DebugHandlersListener";

/// `ConsoleEvents::COMMAND`.
const CONSOLE_COMMAND: &str = "console.command";

/// `DebugHandlersListener`.
pub struct DebugHandlersListener {
    /// `$earlyHandler` when it is an `ErrorHandler` (the only use). Weak: the
    /// handler gets a handler that holds the kernel, which holds this
    /// listener, and PHP frees such a circle.
    early_handler: Weak<ErrorHandler>,
    exception_handler: Mutex<Option<ExceptionCallable>>,
    web_mode: WebMode,
    first_call: AtomicBool,
    /// `$hasTerminatedWithException`, shared with the kernel's handler
    /// (PHP's reference).
    has_terminated_with_exception: Arc<AtomicBool>,
    /// `$configuredErrorHandler`.
    configured_error_handler: Mutex<Weak<ErrorHandler>>,
    /// `$installedExceptionHandler`.
    installed_exception_handler: Mutex<Option<Installed>>,
}

/// `bool|\Closure $webMode`.
#[derive(Clone)]
pub enum WebMode {
    Bool(bool),
    /// Called only when a console event needs the value.
    Closure(Arc<dyn Fn() -> Result<bool, Thrown> + Send + Sync>),
}

impl From<bool> for WebMode {
    fn from(web_mode: bool) -> Self {
        Self::Bool(web_mode)
    }
}

impl WebMode {
    fn get(&self) -> Result<bool, Thrown> {
        match self {
            Self::Bool(web_mode) => Ok(*web_mode),
            Self::Closure(closure) => closure(),
        }
    }
}

/// The exception handler that was set for the main request: the error
/// handler, its exception handler, and the one that it replaced. The first two
/// are weak, because the exception handler holds the kernel, which holds the
/// listener.
struct Installed {
    handler: Weak<ErrorHandler>,
    exception_handler: WeakCallable<ExceptionFn>,
    previous: Option<ExceptionHandler>,
}

impl Installed {
    /// `$handler === $exceptionHandler`.
    fn is(&self, handler: Option<&ExceptionHandler>) -> bool {
        let own = self.exception_handler.upgrade();
        own.is_some_and(|own| handler == Some(&ExceptionHandler::Callable(own)))
    }
}

/// What a kernel event gives the listener: `isMainRequest()`,
/// `getKernel()` and `getRequest()`.
struct KernelEventView {
    is_main_request: bool,
    kernel: KernelRef,
    request: RequestHandle,
}

/// `$event instanceof KernelEvent`: the event's parts.
fn kernel_event(event: &dyn EventObject) -> Option<KernelEventView> {
    macro_rules! view {
        ($($type:ty),+) => {
            $(
                if let Some(e) = event.downcast_ref::<$type>() {
                    return Some(KernelEventView {
                        is_main_request: e.is_main_request(),
                        kernel: e.get_kernel().clone(),
                        request: e.get_request().clone(),
                    });
                }
            )+
        };
    }
    view!(
        KernelEvent,
        RequestEvent,
        ResponseEvent,
        FinishRequestEvent,
        TerminateEvent,
        ViewEvent,
        ExceptionEvent,
        ControllerEvent,
        ControllerArgumentsEvent
    );
    None
}

/// `$event instanceof ConsoleEvent`: the event as one.
fn console_event(event: &dyn EventObject) -> Option<&ConsoleEvent> {
    macro_rules! base {
        ($($type:ty),+) => {
            $(
                if let Some(e) = event.downcast_ref::<$type>() {
                    return Some(e);
                }
            )+
        };
    }
    base!(
        ConsoleCommandEvent,
        ConsoleErrorEvent,
        ConsoleTerminateEvent,
        ConsoleSignalEvent,
        ConsoleAlarmEvent
    );
    None
}

/// `$handler = set_exception_handler('var_dump'); $handler = \is_array($handler) ? $handler[0] : null; restore_exception_handler();`
/// when `$handler` is an `ErrorHandler`.
fn current_error_handler() -> Option<Arc<ErrorHandler>> {
    let handler = engine::set_exception_handler(Some(ExceptionCallable::function("var_dump")));
    engine::restore_exception_handler();
    handler.and_then(|h| h.object::<ErrorHandler>())
}

/// The kernel's handler: `$kernel->terminateWithException($e, $request)`,
/// once; a later throwable is thrown again.
fn kernel_handler(
    kernel: KernelRef,
    request: RequestHandle,
    has_run: Arc<AtomicBool>,
) -> ExceptionCallable {
    ExceptionCallable::closure(Arc::new(move |e: Thrown| {
        if has_run.load(Ordering::SeqCst) {
            return Err(e);
        }
        has_run.store(true, Ordering::SeqCst);
        let Some(kernel) = kernel.as_http_kernel() else {
            return Ok(());
        };
        let exception: Throwable = Arc::new(e);
        kernel
            .terminate_with_exception(exception, Some(request.clone()))
            .map_err(|e| to_thrown(&*e))
    }))
}

/// The console handler: `$app->renderThrowable($e, $output)`.
fn console_handler(app: ApplicationHandle, output: SharedOutputRef) -> ExceptionCallable {
    ExceptionCallable::closure(Arc::new(move |e: Thrown| {
        let mut output = output.lock().unwrap_or_else(PoisonError::into_inner);
        let output: &mut dyn OutputInterface = &mut *output;
        let error = ConsoleError::Thrown(e);
        let result = match output.get_error_output() {
            Some(error_output) => app.application().render_throwable(&error, error_output),
            None => app.application().render_throwable(&error, output),
        };
        result.map_err(ConsoleError::into_thrown)
    }))
}

/// `$event->getOutput()`: the caller's output when the event shares it,
/// else a `ConsoleOutput` with the event output's state.
fn console_output(event: &ConsoleEvent) -> SharedOutputRef {
    if let Some(output) = event.shared_output() {
        return output;
    }
    let state = event.output();
    Arc::new(Mutex::new(ConsoleOutput::new(
        state.get_verbosity(),
        Some(state.is_decorated()),
        None,
    )))
}

impl std::fmt::Debug for DebugHandlersListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DebugHandlersListener")
            .field("first_call", &self.first_call)
            .finish_non_exhaustive()
    }
}

impl DebugHandlersListener {
    /// `new DebugHandlersListener($exceptionHandler, $webMode)`; a
    /// `null` web mode is PHP's CLI SAPI: `false`.
    pub fn new(exception_handler: Option<ExceptionCallable>, web_mode: Option<WebMode>) -> Self {
        Self {
            early_handler: current_error_handler()
                .as_ref()
                .map_or_default(Arc::downgrade),
            exception_handler: Mutex::new(exception_handler),
            web_mode: web_mode.unwrap_or(WebMode::Bool(false)),
            first_call: AtomicBool::new(true),
            has_terminated_with_exception: Arc::new(AtomicBool::new(false)),
            configured_error_handler: Mutex::new(Weak::new()),
            installed_exception_handler: Mutex::new(None),
        }
    }

    fn installed(&self) -> std::sync::MutexGuard<'_, Option<Installed>> {
        self.installed_exception_handler
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `reset()`: restores the exception handler replaced for the main
    /// request, so that the error handler doesn't keep the kernel and the
    /// request alive.
    pub fn reset(&self) {
        let Some(installed) = self.installed().take() else {
            return;
        };
        let Some(handler) = installed.handler.upgrade() else {
            return;
        };
        let current = handler.set_exception_handler(installed.previous.clone());
        if !installed.is(current.as_ref()) {
            handler.set_exception_handler(current);
        }
    }

    fn exception_handler(&self) -> std::sync::MutexGuard<'_, Option<ExceptionCallable>> {
        self.exception_handler
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `configure($event)`: configures the error handler.
    ///
    /// # Errors
    ///
    /// What `ErrorHandler::setLoggers()` throws.
    pub fn configure(&self, event: Option<&dyn EventObject>) -> Result<(), Thrown> {
        let console = event.and_then(console_event);
        if console.is_some() && self.web_mode.get()? {
            return Ok(());
        }
        let kernel = event.and_then(kernel_event);
        let skip = match &kernel {
            None => !self.first_call.load(Ordering::SeqCst),
            Some(kernel) => !kernel.is_main_request,
        };
        if skip {
            return Ok(());
        }
        self.first_call.store(false, Ordering::SeqCst);
        self.has_terminated_with_exception
            .store(false, Ordering::SeqCst);
        let mut has_run = false;

        let mut exception_handler = self.exception_handler();
        if exception_handler.is_none() {
            if let Some(kernel) = kernel {
                if kernel.kernel.as_http_kernel().is_some() {
                    has_run = true;
                    *exception_handler = Some(kernel_handler(
                        kernel.kernel,
                        kernel.request,
                        Arc::clone(&self.has_terminated_with_exception),
                    ));
                }
            } else if let Some(console) = console {
                let app = console
                    .get_command()
                    .and_then(|command| command.lock().get_application().cloned());
                if let Some(app) = app {
                    *exception_handler = Some(console_handler(app, console_output(console)));
                }
            }
        }
        let Some(callable) = exception_handler.take() else {
            return Ok(());
        };
        drop(exception_handler);

        let Some(handler) = current_error_handler().or_else(|| self.early_handler.upgrade()) else {
            return Ok(());
        };
        let exception_handler = callable.downgrade();
        let mut previous =
            handler.set_exception_handler(Some(ExceptionHandler::Callable(callable)));
        if has_run {
            let mut installed = self.installed();
            if let Some(installed) = &*installed
                && installed.is(previous.as_ref())
            {
                previous.clone_from(&installed.previous);
            }
            *installed = Some(Installed {
                handler: Arc::downgrade(&handler),
                exception_handler,
                previous,
            });
        }
        let is_configured = {
            let mut configured = self
                .configured_error_handler
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let is_configured = configured
                .upgrade()
                .is_some_and(|configured| Arc::ptr_eq(&configured, &handler));
            if has_run {
                *configured = Arc::downgrade(&handler);
            }
            is_configured
        };
        if has_run && !is_configured {
            let throw_at = handler.throw_at(0, false)
                | E_ERROR
                | E_CORE_ERROR
                | E_COMPILE_ERROR
                | E_USER_ERROR
                | E_RECOVERABLE_ERROR
                | E_PARSE;
            let loggers = handler
                .set_loggers(Vec::new())?
                .into_iter()
                .filter(|entry| entry.r#type & throw_at != 0)
                .map(|entry| {
                    (
                        entry.r#type,
                        LoggerSpec {
                            logger: None,
                            level: Some(entry.level),
                        },
                    )
                })
                .collect();

            // Assume $kernel->terminateWithException() will log uncaught exceptions appropriately
            handler.set_loggers(loggers)?;
        }
        Ok(())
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
            "configure" => self.configure(Some(event)).map_err(Into::into),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for DebugHandlersListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}

/// A PHP callable argument as an exception handler: a `\Closure` is
/// called with the throwable; another callable cannot be called from
/// Rust, and is refused.
fn exception_callable(value: Value) -> Result<Option<ExceptionCallable>, Thrown> {
    if value.is_null() {
        return Ok(None);
    }
    let Value::Object(object) = &value else {
        return Err(not_callable());
    };
    if object.downcast_ref::<Closure>().is_none() {
        return Err(not_callable());
    }
    Ok(Some(ExceptionCallable::closure(Arc::new(
        move |e: Thrown| {
            if let Value::Object(object) = &value
                && let Some(closure) = object.downcast_ref::<Closure>()
            {
                closure.call(&[ThrowableObject::value(Arc::new(e))])?;
            }
            Ok(())
        },
    ))))
}

/// The `TypeError` of a non-callable `$exceptionHandler`.
fn not_callable() -> Thrown {
    Thrown::new(
        "TypeError",
        "Symfony\\Component\\HttpKernel\\EventListener\\DebugHandlersListener::__construct(): Argument #1 ($exceptionHandler) must be of type ?callable",
        0,
    )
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
                let exception_handler = exception_callable(argument(0, "exceptionHandler"))
                    .map_err(|e| {
                        symfony_dependency_injection::exception::from_thrown(
                            &e.class,
                            &String::from_utf8_lossy(e.message.as_bytes()),
                        )
                    })?;
                let web_mode = match argument(1, "webMode") {
                    Value::Null => None,
                    Value::Object(object) if object.downcast_ref::<Closure>().is_some() => {
                        Some(WebMode::Closure(Arc::new(move || {
                            object
                                .downcast_ref::<Closure>()
                                .map_or(Ok(false), |closure| {
                                    closure.call(&[]).map(|value| value.is_truthy())
                                })
                        })))
                    }
                    value => Some(WebMode::Bool(value.is_truthy())),
                };
                let listener = Arc::new(DebugHandlersListener::new(exception_handler, web_mode));
                let reset = Arc::clone(&listener);
                Ok(CallableObject::subscriber(listener)
                    .with_methods(&["reset"], move |_, _| {
                        reset.reset();
                        Some(Ok(Value::Null))
                    })
                    .into_value())
            }),
    );
}

/// `EventSubscriberInterface::class`.
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";
