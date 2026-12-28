//! The constructors a container's class registry gives the `debug.*`
//! services of `FrameworkBundle`'s `debug.php`: `new Stopwatch($morePrecision)`
//! (`debug.stopwatch`) and `new TraceableEventDispatcher($dispatcher,
//! $stopwatch, $logger, $requestStack, $disabled)`
//! (`debug.event_dispatcher`, decorating `event_dispatcher`).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_event_dispatcher::debug::{Options, RequestId, RequestStack as TracedRequestStack};
use symfony_event_dispatcher::dependency_injection::{EventDispatcherObject, full_dispatcher_of};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_stopwatch::Stopwatch;

use super::traceable_event_dispatcher::{Disabled, traceable_event_dispatcher};
use crate::data_collector::event_data_collector::request_id;
use crate::services::argument;

/// `Stopwatch::class`.
pub const STOPWATCH: &str = "Symfony\\Component\\Stopwatch\\Stopwatch";

/// `TraceableEventDispatcher::class` (this namespace's).
pub const TRACEABLE_EVENT_DISPATCHER: &str =
    "Symfony\\Component\\HttpKernel\\Debug\\TraceableEventDispatcher";

/// Its parent, symfony/event-dispatcher's `TraceableEventDispatcher`.
const BASE_TRACEABLE_EVENT_DISPATCHER: &str =
    "Symfony\\Component\\EventDispatcher\\Debug\\TraceableEventDispatcher";

/// A `Stopwatch` as a PHP object.
#[derive(Debug, Clone)]
pub struct StopwatchObject(pub Arc<Stopwatch>);

impl StopwatchObject {
    /// The stopwatch a PHP value holds.
    pub fn of(value: &Value) -> Option<Arc<Stopwatch>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.0))
    }
}

impl PhpObject for StopwatchObject {
    fn class(&self) -> &str {
        STOPWATCH
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case("Symfony\\Contracts\\Service\\ResetInterface")
    }

    fn methods(&self) -> Vec<String> {
        vec!["reset".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        name.eq_ignore_ascii_case("reset").then(|| {
            self.0.reset();
            Ok(Value::Null)
        })
    }
}

/// `RequestStack::getCurrentRequest()` reduced to its identity, for the
/// dispatcher's per-request traces.
struct CurrentRequest(RequestStack);

impl TracedRequestStack for CurrentRequest {
    fn current_request(&self) -> Option<RequestId> {
        self.0
            .get_current_request()
            .and_then(|handle| handle.with(request_id))
    }
}

/// `TypeError`: the argument is not of the type the constructor
/// declares.
fn type_error(class: &str, position: i64, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {type_name}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// `new TraceableEventDispatcher(...)`.
fn construct_traceable_event_dispatcher(arguments: &PhpArray) -> Result<Value> {
    let class = TRACEABLE_EVENT_DISPATCHER;
    let dispatcher_value = argument(arguments, 0, "dispatcher");
    let dispatcher = full_dispatcher_of(&dispatcher_value).ok_or_else(|| {
        type_error(
            class,
            0,
            "dispatcher",
            "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface",
            &dispatcher_value,
        )
    })?;
    let stopwatch_value = argument(arguments, 1, "stopwatch");
    let stopwatch = StopwatchObject::of(&stopwatch_value)
        .ok_or_else(|| type_error(class, 1, "stopwatch", STOPWATCH, &stopwatch_value))?;
    let logger = logger_of(&argument(arguments, 2, "logger"));
    let request_stack = RequestStackObject::stack(&argument(arguments, 3, "requestStack"))
        .map(|stack| Arc::new(CurrentRequest(stack)) as Arc<dyn TracedRequestStack>);
    let disabled_value = argument(arguments, 4, "disabled");
    let disabled: Option<Disabled> = match &disabled_value {
        Value::Null => None,
        Value::Object(object) => {
            let object = Arc::clone(object);
            Some(Arc::new(move || {
                object
                    .call_method("__invoke", &[])
                    .and_then(Result::ok)
                    .is_some_and(|value| value.is_truthy())
            }))
        }
        other => {
            return Err(type_error(class, 4, "disabled", "?Closure", other));
        }
    };
    let traceable = traceable_event_dispatcher(
        dispatcher,
        stopwatch,
        Options {
            logger,
            request_stack,
            ..Options::default()
        },
        disabled,
    );
    let reset = Arc::clone(&traceable);
    let source: Arc<dyn std::any::Any + Send + Sync> = traceable.clone();
    Ok(EventDispatcherObject::full(class, traceable)
        .with_source(source)
        .with_parents(&[BASE_TRACEABLE_EVENT_DISPATCHER])
        .with_reset(move || reset.reset())
        .into_value())
}

/// Declares the constructors of [`STOPWATCH`] and
/// [`TRACEABLE_EVENT_DISPATCHER`] to `registry`, keeping what it records
/// of the classes.
pub fn register_classes(registry: &mut ClassRegistry) {
    let add =
        |registry: &mut ClassRegistry, class: &str, constructor: fn(&PhpArray) -> Result<Value>| {
            let metadata = registry
                .class(class)
                .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
                .with_constructor(constructor);
            registry.add_class(metadata);
        };
    add(registry, STOPWATCH, |arguments| {
        let more_precision = argument(arguments, 0, "morePrecision").is_truthy();
        Ok(Value::new_object(StopwatchObject(Arc::new(
            Stopwatch::new(more_precision),
        ))))
    });
    add(
        registry,
        TRACEABLE_EVENT_DISPATCHER,
        construct_traceable_event_dispatcher,
    );
}
