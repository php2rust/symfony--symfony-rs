//! The `EventListener` namespace, and its classes for a container's
//! class registry ([`register_classes`]).
//!
//! Upstream: none

pub mod console_locale_listener;
pub mod console_profiler_listener;
pub mod suggest_missing_package_subscriber;

use std::sync::Arc;

pub use console_locale_listener::ConsoleLocaleListener;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
pub use suggest_missing_package_subscriber::SuggestMissingPackageSubscriber;
use symfony_dependency_injection::bundle_support::service;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::debug::services::StopwatchObject;
use symfony_http_kernel::profiler::services::ProfilerObject;
use symfony_routing::service_url_generator::ServiceUrlGenerator;

/// `Symfony\Component\EventDispatcher\EventSubscriberInterface`.
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";

/// Declares to `registry` the listener classes with their constructors,
/// which give the listener objects an event dispatcher calls.
pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_implementation(
        ClassMetadata::class(console_locale_listener::CLASS)
            .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
            .with_constructor(|arguments| {
                let default_locale = argument(arguments, 0, "defaultLocale")
                    .to_php_string()
                    .unwrap_or_default();
                let stack = argument(arguments, 1, "requestStack");
                let stack = RequestStackObject::stack(&stack).ok_or_else(|| {
                    service::type_error(
                        console_locale_listener::CLASS,
                        1,
                        "requestStack",
                        "Symfony\\Component\\HttpFoundation\\RequestStack",
                        &stack,
                    )
                })?;
                Ok(
                    CallableObject::subscriber(Arc::new(ConsoleLocaleListener::new(
                        default_locale,
                        stack,
                    )))
                    .into_value(),
                )
            }),
    );
    registry.add_implementation(
        ClassMetadata::class(console_profiler_listener::CLASS)
            .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
            .with_constructor(construct_console_profiler_listener),
    );
    registry.add_implementation(
        ClassMetadata::class(suggest_missing_package_subscriber::CLASS)
            .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
            .with_constructor(|_| {
                Ok(
                    CallableObject::subscriber(Arc::new(SuggestMissingPackageSubscriber::new()))
                        .into_value(),
                )
            }),
    );
}

/// `$arguments[$i]` or `$arguments[$name]`.
fn argument(arguments: &PhpArray, i: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(i))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

fn type_error(position: i64, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{}::__construct(): Argument #{position} (${name}) must be of type {type_name}, {} given",
            console_profiler_listener::CLASS,
            given.debug_type()
        ),
    )
}

/// `new ConsoleProfilerListener($profiler, $requestStack, $stopwatch,
/// $cliMode, $urlGenerator)`.
fn construct_console_profiler_listener(arguments: &PhpArray) -> Result<Value> {
    // `.lazy_profiler`: a lazy proxy of `profiler`, made real at the first
    // use (the profiler depends on the event dispatcher, which holds this
    // listener).
    let profiler_value = argument(arguments, 0, "profiler");
    let stack_value = argument(arguments, 1, "requestStack");
    let request_stack = RequestStackObject::stack(&stack_value).ok_or_else(|| {
        type_error(
            2,
            "requestStack",
            "Symfony\\Component\\HttpFoundation\\RequestStack",
            &stack_value,
        )
    })?;
    let stopwatch_value = argument(arguments, 2, "stopwatch");
    let stopwatch = StopwatchObject::of(&stopwatch_value).ok_or_else(|| {
        type_error(
            3,
            "stopwatch",
            "Symfony\\Component\\Stopwatch\\Stopwatch",
            &stopwatch_value,
        )
    })?;
    let cli_mode = argument(arguments, 3, "cliMode").is_truthy();
    let router = argument(arguments, 4, "urlGenerator");
    let url_generator = (!router.is_null()).then(|| {
        Arc::new(ServiceUrlGenerator::new(router)) as console_profiler_listener::UrlGenerator
    });
    let factory: console_profiler_listener::ProfilerFactory = Box::new(move || {
        let value =
            symfony_dependency_injection::service_object::initialize_lazy_object(&profiler_value)
                .map_err(|e| Arc::new(e) as symfony_http_kernel::exception::Throwable)?;
        ProfilerObject::of(&value).ok_or_else(|| {
            Arc::new(type_error(
                1,
                "profiler",
                "Symfony\\Component\\HttpKernel\\Profiler\\Profiler",
                &value,
            )) as symfony_http_kernel::exception::Throwable
        })
    });
    Ok(CallableObject::subscriber(Arc::new(
        console_profiler_listener::ConsoleProfilerListener::with_lazy_profiler(
            factory,
            request_stack,
            stopwatch,
            cli_mode,
        )
        .with_url_generator(url_generator),
    ))
    .into_value())
}
