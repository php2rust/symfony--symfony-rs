//! Port of Symfony\Component\HttpKernel\EventListener\ErrorListener.php:
//! logs a throwable the kernel caught, turns it into an `HttpException`
//! when the configuration or a `#[WithHttpStatus]` attribute says so, and
//! renders it with the error controller in a sub-request.
//!
//! Differences:
//! - there is no PHP `ErrorHandler` to enhance the error with;
//! - the sub-request's `logger` attribute is null:
//!   `DebugLoggerConfigurator::getDebugLogger()` is not ported;
//! - when the error controller throws an `\Exception`, PHP sets the
//!   caught throwable as the previous of the last throwable in its chain
//!   by reflection; here the chain is rebuilt with it
//!   ([`with_innermost_previous`]), so the rethrown throwable is a copy;
//! - a Rust error has no PHP file or line (PLAN.md decision 23): the log
//!   message names them only when the throwable has them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/ErrorListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use psr_log::{ContextValue, LogLevel, LoggerInterface};
use symfony_error_handler::FlattenException;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request::Duplicate;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::attribute::WithHttpStatus;
use crate::event::{ControllerArgumentsEvent, ExceptionEvent, ResponseEvent};
use crate::exception::{
    HTTP_EXCEPTION_INTERFACE, HttpArgs, HttpException, PhpClass, PhpException, Throwable,
    attribute_status, instance_of,
};
use crate::http_kernel::{HttpKernelInterface, KernelEvents};
use crate::throwable_object::{
    ErrorView, ThrowableObject, is_error, throwable_of, with_innermost_previous,
};
use crate::thrown::http_status;
use crate::user_exception::{ExceptionAttribute, ExceptionClass, UserException};

/// `Symfony\Component\HttpKernel\EventListener\ErrorListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\ErrorListener";

/// One `$exceptionsMapping` entry's configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExceptionMapping {
    /// `log_level`.
    pub log_level: Option<LogLevel>,
    /// `status_code`.
    pub status_code: Option<i64>,
    /// `log_channel`.
    pub log_channel: Option<String>,
}

/// `ErrorListener`.
#[derive(Clone)]
pub struct ErrorListener {
    controller: Value,
    logger: Option<Arc<dyn LoggerInterface>>,
    debug: bool,
    exceptions_mapping: Vec<(String, ExceptionMapping)>,
    loggers: Vec<(String, Arc<dyn LoggerInterface>)>,
}

impl std::fmt::Debug for ErrorListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ErrorListener")
            .field("controller", &self.controller)
            .field("debug", &self.debug)
            .field("exceptions_mapping", &self.exceptions_mapping)
            .finish_non_exhaustive()
    }
}

impl ErrorListener {
    /// `new ErrorListener($controller, $logger, $debug,
    /// $exceptionsMapping, $loggers)`: the controller is the
    /// `_controller` attribute's value (`null` renders nothing).
    pub fn new(
        controller: Value,
        logger: Option<Arc<dyn LoggerInterface>>,
        debug: bool,
        exceptions_mapping: Vec<(String, ExceptionMapping)>,
        loggers: Vec<(String, Arc<dyn LoggerInterface>)>,
    ) -> Self {
        Self {
            controller,
            logger,
            debug,
            exceptions_mapping,
            loggers,
        }
    }

    /// The `$controller` property.
    pub fn controller(&self) -> &Value {
        &self.controller
    }

    /// The `$logger` property.
    pub fn logger(&self) -> Option<&Arc<dyn LoggerInterface>> {
        self.logger.as_ref()
    }

    /// `logKernelException($event)`.
    pub fn log_kernel_exception(&self, event: &mut ExceptionEvent) {
        let original = Arc::clone(event.get_throwable());
        let mut throwable = Arc::clone(&original);
        let log_channel = self.resolve_log_channel(&*throwable);

        for (class, config) in &self.exceptions_mapping {
            let Some(status_code) = config.status_code.filter(|s| *s != 0) else {
                continue;
            };
            if !instance_of(&*throwable, class) {
                continue;
            }
            let http = http_status(&*throwable);
            if http
                .as_ref()
                .is_none_or(|(status, _)| *status != status_code)
            {
                let headers = http.map_or_default(|(_, headers)| headers);
                throwable = http_exception(status_code, &throwable, headers);
                event.set_throwable(Arc::clone(&throwable));
            }
            break;
        }

        // There's no specific status code defined in the configuration for this exception
        if !instance_of(&*throwable, HTTP_EXCEPTION_INTERFACE)
            && let Some(ExceptionAttribute::WithHttpStatus(with_http_status)) =
                inherited_attribute(&*throwable, AttributeKind::WithHttpStatus)
        {
            throwable = http_exception(
                with_http_status.status_code,
                &throwable,
                with_http_status.headers,
            );
            event.set_throwable(Arc::clone(&throwable));
        }

        let log_level = self.resolve_log_level(&*original, Some(&*throwable));
        let view = ErrorView(&*throwable);
        let e = without_anonymous_names(&view);
        let message = format!(
            "Uncaught PHP Exception {}: \"{}\" at {} line {}",
            e.get_class(),
            e.get_message().to_string_lossy(),
            basename(&symfony_error_handler::Throwable::file(&view)),
            symfony_error_handler::Throwable::line(&view)
        );
        self.log_exception(&throwable, &message, Some(log_level), log_channel);
    }

    /// `onKernelException($event)`.
    ///
    /// # Errors
    ///
    /// What the error controller's sub-request throws, with the caught
    /// throwable at the end of its chain when it is an `\Exception`.
    pub fn on_kernel_exception(&self, event: &mut ExceptionEvent) -> Result<(), Throwable> {
        if self.controller.is_null() {
            return Ok(());
        }
        if !self.debug && event.is_kernel_terminating() {
            return Ok(());
        }

        let throwable = Arc::clone(event.get_throwable());
        let request = self.duplicate_request(&throwable, event.get_request())?;

        let response =
            match event
                .get_kernel()
                .handle(&request, <dyn HttpKernelInterface>::SUB_REQUEST, false)
            {
                Ok(response) => response,
                Err(e) if is_error(&*e) => return Err(e),
                Err(e) => {
                    let view = ErrorView(&*e);
                    let f = without_anonymous_names(&view);
                    let message = format!(
                        "Exception thrown when handling an exception ({}: {} at {} line {})",
                        f.get_class(),
                        f.get_message().to_string_lossy(),
                        basename(&symfony_error_handler::Throwable::file(&view)),
                        symfony_error_handler::Throwable::line(&view)
                    );
                    self.log_exception(&e, &message, None, None);

                    // The caught throwable is already in the chain.
                    let mut prev: Option<&(dyn std::error::Error + 'static)> = Some(&*e);
                    while let Some(wrapper) = prev {
                        if std::ptr::addr_eq(wrapper, Arc::as_ptr(&throwable)) {
                            return Err(e);
                        }
                        prev = wrapper.source();
                    }
                    return Err(with_innermost_previous(&*e, &throwable).unwrap_or(e));
                }
            };

        event.set_response(response);

        if self.debug {
            event.get_request().with_mut(|request| {
                request
                    .attributes_mut()
                    .set("_remove_csp_headers", Value::Bool(true));
            });
        }
        Ok(())
    }

    /// `removeCspHeader($event)`.
    pub fn remove_csp_header(&self, event: &ResponseEvent) {
        if !self.debug {
            return;
        }
        let remove = event.get_request().with(|request| {
            request
                .attributes()
                .get("_remove_csp_headers", Value::Bool(false))
                .is_truthy()
        });
        if remove {
            event
                .get_response()
                .with_mut(|response| response.headers_mut().remove("Content-Security-Policy"));
        }
    }

    /// `onControllerArguments($event)`: an `$exception` argument without a
    /// type, or typed `FlattenException`, gets the flattened exception.
    #[expect(
        clippy::unused_self,
        reason = "a listener method, called on the listener like PHP's"
    )]
    pub fn on_controller_arguments(&self, event: &ControllerArgumentsEvent) {
        let e = event
            .get_request()
            .with(|request| request.attributes().get("exception", Value::Null));
        let Some(throwable) = throwable_of(&e) else {
            return;
        };
        let arguments = event.get_arguments();
        let Some(k) = arguments.iter().position(|argument| argument.identical(&e)) else {
            return;
        };
        let controller = event.get_controller();
        let Some(parameter) = controller.parameters().get(k) else {
            return;
        };
        let named = parameter
            .type_name
            .as_deref()
            .filter(|t| !t.contains('|') && !t.contains('&'));
        if named.is_none_or(|name| name.trim_start_matches('\\') == FlattenException::CLASS) {
            let mut arguments = arguments;
            arguments[k] = Value::new_object(FlattenException::create_from_throwable(
                &ErrorView(&*throwable),
                None,
                PhpArray::new(),
            ));
            event.set_arguments(arguments);
        }
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::CONTROLLER_ARGUMENTS,
                Subscription::Method("onControllerArguments"),
            ),
            (
                KernelEvents::EXCEPTION,
                Subscription::Methods(vec![("logKernelException", 0), ("onKernelException", -128)]),
            ),
            (
                KernelEvents::RESPONSE,
                Subscription::Prioritized("removeCspHeader", -128),
            ),
        ]
    }

    /// `logException($exception, $message, $logLevel, $logChannel)`.
    fn log_exception(
        &self,
        exception: &Throwable,
        message: &str,
        log_level: Option<LogLevel>,
        log_channel: Option<String>,
    ) {
        let log_channel = log_channel.or_else(|| self.resolve_log_channel(&**exception));
        let log_level = log_level.unwrap_or_else(|| self.resolve_log_level(&**exception, None));
        let Some(logger) = self.get_logger(log_channel.as_deref()) else {
            return;
        };

        // Keep placeholders in the message literal when logging the exception context.
        let message = message.replace("{exception}", "{ exception }");

        logger.log(
            log_level,
            &message,
            vec![(
                "exception".to_owned(),
                ContextValue::Exception(Arc::clone(exception)),
            )],
        );
    }

    /// `resolveLogLevel($throwable, $convertedThrowable)`.
    fn resolve_log_level(
        &self,
        throwable: &(dyn std::error::Error + 'static),
        converted: Option<&(dyn std::error::Error + 'static)>,
    ) -> LogLevel {
        for (class, config) in &self.exceptions_mapping {
            if let Some(level) = config.log_level
                && instance_of(throwable, class)
            {
                return level;
            }
        }

        if let Some(ExceptionAttribute::WithLogLevel(with_log_level)) =
            inherited_attribute(throwable, AttributeKind::WithLogLevel)
        {
            return with_log_level.log_level();
        }

        let throwable = converted.unwrap_or(throwable);
        match http_status(throwable) {
            Some((status, _)) if status < 500 => LogLevel::Warning,
            _ => LogLevel::Critical,
        }
    }

    /// `resolveLogChannel($throwable)`.
    fn resolve_log_channel(&self, throwable: &(dyn std::error::Error + 'static)) -> Option<String> {
        self.exceptions_mapping
            .iter()
            .find(|(class, config)| config.log_channel.is_some() && instance_of(throwable, class))
            .and_then(|(_, config)| config.log_channel.clone())
    }

    /// `duplicateRequest($exception, $request)`.
    fn duplicate_request(
        &self,
        exception: &Throwable,
        request: &RequestHandle,
    ) -> Result<RequestHandle, Throwable> {
        let mut attributes = PhpArray::new();
        attributes.insert("_controller", self.controller.clone());
        attributes.insert("exception", ThrowableObject::value(Arc::clone(exception)));
        attributes.insert("logger", Value::Null);
        let mut duplicate = request
            .with_mut(|request| {
                request.duplicate(Duplicate {
                    attributes: Some(attributes),
                    ..Duplicate::default()
                })
            })
            .map_err(|e| Arc::new(e) as Throwable)?;
        duplicate.set_method("GET");
        Ok(Handle::new(duplicate))
    }

    /// `getLogger($logChannel)`.
    fn get_logger(&self, log_channel: Option<&str>) -> Option<&Arc<dyn LoggerInterface>> {
        match log_channel.filter(|c| !c.is_empty() && *c != "0") {
            Some(channel) => self
                .loggers
                .iter()
                .find(|(name, _)| name == channel)
                .map(|(_, logger)| logger)
                .or(self.logger.as_ref()),
            None => self.logger.as_ref(),
        }
    }
}

/// `HttpException::fromStatusCode($statusCode, $throwable->getMessage(),
/// $throwable, $headers)`.
fn http_exception(status_code: i64, throwable: &Throwable, headers: PhpArray) -> Throwable {
    let view = ErrorView(&**throwable);
    HttpException::from_status_code(
        status_code,
        HttpArgs {
            message: symfony_error_handler::Throwable::message(&view),
            previous: Some(Arc::clone(throwable)),
            code: 0,
            headers,
        },
    )
    .throwable()
}

/// `get_debug_type($e)` and `(new FlattenException())->setMessage($e->getMessage())`:
/// the class and the message without the names of anonymous classes.
fn without_anonymous_names(e: &ErrorView<'_>) -> FlattenException {
    let mut flatten = FlattenException::new();
    flatten
        .set_class(symfony_error_handler::Throwable::class(e))
        .set_message(symfony_error_handler::Throwable::message(e));
    flatten
}

/// `basename($path)`.
pub(crate) fn basename(path: &PhpString) -> String {
    String::from_utf8_lossy(php2rs_compatibility_tools::value::path::basename(
        path.as_bytes(),
    ))
    .into_owned()
}

/// Which attribute `getInheritedAttribute()` looks for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AttributeKind {
    WithHttpStatus,
    WithLogLevel,
}

impl AttributeKind {
    fn first(self, attributes: &[ExceptionAttribute]) -> Option<&ExceptionAttribute> {
        attributes.iter().find(|a| {
            matches!(
                (self, a),
                (Self::WithHttpStatus, ExceptionAttribute::WithHttpStatus(_))
                    | (Self::WithLogLevel, ExceptionAttribute::WithLogLevel(_))
            )
        })
    }
}

/// `getInheritedAttribute($throwable::class, $attribute)`: the class's own
/// attribute or its nearest parent's, else one on an interface that the
/// class with the attribute does not already implement (the last found
/// wins). Declared classes ([`UserException`]) carry attributes, and the
/// classes [`attribute_status`] knows.
fn inherited_attribute(
    throwable: &(dyn std::error::Error + 'static),
    kind: AttributeKind,
) -> Option<ExceptionAttribute> {
    let Some(e) = throwable.downcast_ref::<UserException>() else {
        let status = attribute_status(throwable).filter(|_| kind == AttributeKind::WithHttpStatus);
        return status.map(|status| {
            ExceptionAttribute::WithHttpStatus(WithHttpStatus::new(status, PhpArray::new()))
        });
    };
    let mut interfaces: Vec<Vec<&'static str>> = Vec::new();
    let mut attribute: Option<ExceptionAttribute> = None;
    let mut parent_interfaces: Vec<&'static str> = Vec::new();
    let mut class: Option<&ExceptionClass> = Some(e.class());
    let all = e.class().class_implements();
    let names = |c: &ExceptionClass| -> Vec<&'static str> {
        c.class_implements().iter().map(|i| i.name).collect()
    };

    while let Some(c) = class {
        if let Some(found) = kind.first(&c.attributes) {
            attribute = Some(found.clone());
            parent_interfaces = names(c);
            break;
        }
        interfaces.push(names(c));
        class = c.parent_class().map(AsRef::as_ref);
    }

    while let Some(level) = interfaces.pop() {
        let own: Vec<&'static str> = level
            .into_iter()
            .filter(|name| !parent_interfaces.contains(name))
            .collect();
        parent_interfaces.extend(own.iter().copied());
        for name in own {
            if let Some(interface) = all.iter().find(|i| i.name == name)
                && let Some(found) = kind.first(&interface.attributes)
            {
                attribute = Some(found.clone());
            }
        }
    }

    attribute
}

impl Callable for ErrorListener {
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
        let type_error = |event_class: &str| -> symfony_event_dispatcher::Throwable {
            Box::new(
                PhpException::new(
                    PhpClass::TypeError,
                    format!(
                        "{CLASS}::{method}(): Argument #1 ($event) must be of type {event_class}"
                    ),
                )
                .throwable(),
            )
        };
        match method {
            "logKernelException" | "onKernelException" => {
                let Some(event) = event.downcast_mut::<ExceptionEvent>() else {
                    return Err(type_error(ExceptionEvent::CLASS));
                };
                if method == "logKernelException" {
                    self.log_kernel_exception(event);
                    Ok(())
                } else {
                    self.on_kernel_exception(event)
                        .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
                }
            }
            "removeCspHeader" => {
                let Some(event) = event.downcast_ref::<ResponseEvent>() else {
                    return Err(type_error(ResponseEvent::CLASS));
                };
                self.remove_csp_header(event);
                Ok(())
            }
            "onControllerArguments" => {
                let Some(event) = event.downcast_ref::<ControllerArgumentsEvent>() else {
                    return Err(type_error(ControllerArgumentsEvent::CLASS));
                };
                self.on_controller_arguments(event);
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ErrorListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
