//! The middleware services of `messenger.php` that need another service:
//! the flow context, the inbox, the chain, the failure dispatcher, the
//! validation, the router's context, the log and the stopwatch.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::logger_object::logger_of;

use super::{
    LocatorContainer, MESSAGE_BUS_INTERFACE, MiddlewareObject, add, argument, bus_of, inbox_of,
    senders_locator_of, simple_middleware, strings, type_error,
};
use crate::MessageBusInterface;
use crate::middleware::{
    ChainMiddleware, DispatchAfterCurrentBusMiddleware, DispatchOnFailureMiddleware,
    FlowContextMiddleware, GenerateId, InboxMiddleware, LoggingMiddleware,
};
use crate::transport::sender::SendersLocatorInterface;

const SENDERS_LOCATOR_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Sender\\SendersLocatorInterface";

/// The bus argument at `position` (from 0).
pub(super) fn bus_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
) -> Result<Arc<dyn MessageBusInterface>> {
    let value = argument(arguments, position, name);
    bus_of(&value).ok_or_else(|| {
        type_error(
            &format!("{class}::__construct"),
            position + 1,
            name,
            MESSAGE_BUS_INTERFACE,
            &value,
        )
    })
}

/// The `?SendersLocatorInterface` argument at `position` (from 0).
fn senders_locator_argument(
    arguments: &PhpArray,
    position: i64,
) -> Option<Arc<dyn SendersLocatorInterface>> {
    senders_locator_of(&argument(arguments, position, "sendersLocator"))
}

/// `new FlowContextMiddleware($identityStamps, $generateId)`.
fn new_flow_context(arguments: &PhpArray) -> Result<Value> {
    let generator = argument(arguments, 1, "generateId");
    let generate_id: Option<GenerateId> = match Closure::from_value(&generator) {
        Some(_) => Some(Arc::new(move || {
            let id = Closure::from_value(&generator)
                .map_or(Ok(Value::Null), |closure| closure.invoke(&[]))
                .map_err(|e| {
                    Arc::new(symfony_dependency_injection::exception::to_thrown(e))
                        as crate::exception::Throwable
                })?;
            php2rs_compatibility_tools::value::ops::to_string(&id)
                .map(|id| id.to_string_lossy().into_owned())
                .map_err(|e| Arc::new(e) as crate::exception::Throwable)
        })),
        None if generator.is_null() => None,
        None => {
            return Err(type_error(
                &format!("{}::__construct", FlowContextMiddleware::CLASS),
                2,
                "generateId",
                "?Closure",
                &generator,
            ));
        }
    };
    let identity_stamps = argument(arguments, 0, "identityStamps").is_truthy();
    Ok(simple_middleware(
        FlowContextMiddleware::CLASS,
        Arc::new(FlowContextMiddleware::new(identity_stamps, generate_id)),
    ))
}

/// `new ChainMiddleware($bus, $sendersLocator)`.
fn new_chain(arguments: &PhpArray) -> Result<Value> {
    let class = ChainMiddleware::CLASS;
    let bus = bus_argument(arguments, class, 0, "bus")?;
    let senders_locator = senders_locator_argument(arguments, 1).ok_or_else(|| {
        type_error(
            &format!("{class}::__construct"),
            2,
            "sendersLocator",
            SENDERS_LOCATOR_INTERFACE,
            &argument(arguments, 1, "sendersLocator"),
        )
    })?;
    Ok(simple_middleware(
        class,
        Arc::new(ChainMiddleware::new(bus, senders_locator)),
    ))
}

/// `new DispatchOnFailureMiddleware($bus, $logger)`.
fn new_dispatch_on_failure(arguments: &PhpArray) -> Result<Value> {
    let class = DispatchOnFailureMiddleware::CLASS;
    let bus = bus_argument(arguments, class, 0, "bus")?;
    let logger = logger_of(&argument(arguments, 1, "logger"));
    Ok(simple_middleware(
        class,
        Arc::new(DispatchOnFailureMiddleware::new(bus, logger)),
    ))
}

/// `new InboxMiddleware($inboxes, $failureTransportNames, $logger)`.
fn new_inbox(arguments: &PhpArray) -> Value {
    let inboxes = Arc::new(LocatorContainer {
        locator: argument(arguments, 0, "inboxes"),
        convert: inbox_of,
    });
    let names = argument(arguments, 1, "failureTransportNames");
    let middleware = Arc::new(InboxMiddleware::new(
        inboxes,
        names.as_array().map_or_default(strings),
        logger_of(&argument(arguments, 2, "logger")),
    ));
    MiddlewareObject::inbox(middleware)
}

/// `new DispatchAfterCurrentBusMiddleware($sendersLocator,
/// $inboxMiddleware)`.
fn new_dispatch_after_current_bus(arguments: &PhpArray) -> Value {
    let inbox = MiddlewareObject::inbox_of(&argument(arguments, 1, "inboxMiddleware"));
    simple_middleware(
        super::DISPATCH_AFTER_CURRENT_BUS,
        Arc::new(DispatchAfterCurrentBusMiddleware::with_inbox(
            senders_locator_argument(arguments, 0),
            inbox,
        )),
    )
}

/// `new LoggingMiddleware($logger, $clock)`: the memory resolver is the
/// default one.
fn new_logging(arguments: &PhpArray) -> Result<Value> {
    let logger = argument(arguments, 0, "logger");
    let clock = symfony_clock::object::clock_of(&argument(arguments, 1, "clock"));
    let logger = logger_of(&logger).ok_or_else(|| {
        type_error(
            &format!("{}::__construct", LoggingMiddleware::CLASS),
            1,
            "logger",
            "Psr\\Log\\LoggerInterface",
            &logger,
        )
    })?;
    Ok(simple_middleware(
        LoggingMiddleware::CLASS,
        Arc::new(LoggingMiddleware::new(logger, clock, None)),
    ))
}

/// `new ValidationMiddleware($validator)` (feature `validator`).
#[cfg(feature = "validator")]
fn new_validation(arguments: &PhpArray) -> Result<Value> {
    use symfony_validator::dependency_injection::validator_services::ValidatorObject;

    let validator = argument(arguments, 0, "validator");
    let validator = ValidatorObject::validator_of(&validator).ok_or_else(|| {
        type_error(
            &format!("{VALIDATION}::__construct"),
            1,
            "validator",
            "Symfony\\Component\\Validator\\Validator\\ValidatorInterface",
            &validator,
        )
    })?;
    Ok(simple_middleware(
        VALIDATION,
        Arc::new(crate::middleware::ValidationMiddleware::new(validator)),
    ))
}

#[cfg(feature = "validator")]
const VALIDATION: &str = "Symfony\\Component\\Messenger\\Middleware\\ValidationMiddleware";

/// The router's context, for the middleware (feature `routing`).
#[cfg(feature = "routing")]
mod router {
    use std::sync::Arc;

    use php2rs_compatibility_tools::value::{Handle, PhpArray, Value};
    use symfony_dependency_injection::exception::Result;
    use symfony_routing::request_context::{RequestContext, RequestContextAwareInterface};
    use symfony_routing::request_context_object::RequestContextObject;

    use super::super::{argument, simple_middleware, type_error};
    use crate::middleware::RouterContextMiddleware;

    pub(super) const CLASS: &str =
        "Symfony\\Component\\Messenger\\Middleware\\RouterContextMiddleware";
    const REQUEST_CONTEXT_AWARE_INTERFACE: &str =
        "Symfony\\Component\\Routing\\RequestContextAwareInterface";

    /// A `RequestContextAwareInterface` service: its `getContext()` at
    /// each use.
    struct Router(Value);

    impl RequestContextAwareInterface for Router {
        fn get_context(&self) -> Handle<RequestContext> {
            self.0
                .as_object()
                .and_then(|object| object.call_method("getContext", &[])?.ok())
                .as_ref()
                .and_then(RequestContextObject::of)
                .map_or_else(
                    || Handle::new(RequestContext::default()),
                    |context| context.handle(),
                )
        }
    }

    /// `new RouterContextMiddleware($router)`.
    pub(super) fn new_router_context(arguments: &PhpArray) -> Result<Value> {
        let router = argument(arguments, 0, "router");
        if !router.as_object().is_some_and(|router| {
            router.instance_of(REQUEST_CONTEXT_AWARE_INTERFACE)
                || router
                    .methods()
                    .iter()
                    .any(|method| method.eq_ignore_ascii_case("getContext"))
        }) {
            return Err(type_error(
                &format!("{CLASS}::__construct"),
                1,
                "router",
                REQUEST_CONTEXT_AWARE_INTERFACE,
                &router,
            ));
        }
        Ok(simple_middleware(
            CLASS,
            Arc::new(RouterContextMiddleware::new(Arc::new(Router(router)))),
        ))
    }
}

/// `new TraceableMiddleware($stopwatch, $busName, $eventCategory)`
/// (feature `data-collector`, as the `debug.stopwatch` service).
#[cfg(feature = "data-collector")]
fn new_traceable(arguments: &PhpArray) -> Result<Value> {
    use symfony_dependency_injection::bundle_support::service::string_argument;
    use symfony_http_kernel::debug::services::StopwatchObject;

    let stopwatch = argument(arguments, 0, "stopwatch");
    let stopwatch = StopwatchObject::of(&stopwatch).ok_or_else(|| {
        type_error(
            &format!("{TRACEABLE}::__construct"),
            1,
            "stopwatch",
            "Symfony\\Component\\Stopwatch\\Stopwatch",
            &stopwatch,
        )
    })?;
    let category = string_argument(arguments, 2, "eventCategory");
    Ok(simple_middleware(
        TRACEABLE,
        Arc::new(crate::middleware::TraceableMiddleware::new(
            stopwatch,
            string_argument(arguments, 1, "busName").unwrap_or_default(),
            category.as_deref(),
        )),
    ))
}

#[cfg(feature = "data-collector")]
const TRACEABLE: &str = "Symfony\\Component\\Messenger\\Middleware\\TraceableMiddleware";

/// Declares the constructors of the middleware to `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, FlowContextMiddleware::CLASS, new_flow_context);
    add(registry, ChainMiddleware::CLASS, new_chain);
    add(
        registry,
        DispatchOnFailureMiddleware::CLASS,
        new_dispatch_on_failure,
    );
    add(registry, InboxMiddleware::CLASS, |a| Ok(new_inbox(a)));
    add(registry, super::DISPATCH_AFTER_CURRENT_BUS, |a| {
        Ok(new_dispatch_after_current_bus(a))
    });
    add(registry, LoggingMiddleware::CLASS, new_logging);
    #[cfg(feature = "validator")]
    add(registry, VALIDATION, new_validation);
    #[cfg(feature = "routing")]
    add(registry, router::CLASS, router::new_router_context);
    #[cfg(feature = "data-collector")]
    add(registry, TRACEABLE, new_traceable);
}
