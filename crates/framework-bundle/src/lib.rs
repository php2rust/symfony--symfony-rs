//! symfony/framework-bundle. So far: the bundle (`FrameworkBundle`), its
//! own compiler passes
//! (`DependencyInjection\Compiler\*` and
//! `DependencyInjection\VirtualRequestStackPass`), its configuration tree
//! (`DependencyInjection\Configuration`), its service files
//! (`Resources/config/*.php`, in [`resources::config`]) and most of its
//! extension (`DependencyInjection\FrameworkExtension`).
//!
//! The passes work on symfony-dependency-injection's `ContainerBuilder`,
//! which runs no PHP: a class is its class metadata in the container's
//! class registry, and a static method a pass calls
//! (`$collectorClass::getTemplate()`) is the value the metadata gives.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod asset_mapper_services;
pub mod asset_services;
pub mod cache_warmer;
mod caching_http_client_services;
pub mod clock_services;
pub mod command;
pub mod console;
pub mod controller;
pub mod data_collector;
pub mod dependency_injection;
pub mod early_expiration_services;
pub mod error_handler;
pub mod event_listener;
pub mod framework_bundle;
pub mod html_sanitizer_services;
pub mod http_cache;
pub mod http_services;
pub mod kernel;
pub mod kernel_browser;
pub mod payload_services;
pub use symfony_dependency_injection::bundle_support::php_functions;
pub mod rate_limiter_services;
pub mod request_services;
pub mod resources;
pub mod routing;
pub mod secrets;
pub mod security_csrf_services;
pub mod serializer_error_renderer;
pub mod session_services;
pub mod string_services;
pub mod test;
pub mod translation;

pub use framework_bundle::FrameworkBundle;
use php_value::Value;
use symfony_dependency_injection::{Error, ErrorKind, Reference};

/// `(string) $value` of a reference, an alias or a string.
fn id_of(value: &Value) -> String {
    if let Some(reference) = Reference::from_value(value) {
        return reference.id().to_string();
    }
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `$id && '.' !== $id[0]`: a non-empty id other than `"0"` that does not
/// start with a dot.
fn is_visible_id(id: &str) -> bool {
    !id.is_empty() && id != "0" && !id.starts_with('.')
}

/// PHP's `Error` (a call on `null`, for example).
fn php_error(message: String) -> Error {
    Error::new(ErrorKind::Other("Error".to_string()), message)
}

/// The Rust constructors of the run-time classes a `FrameworkBundle`
/// kernel's services use: the cache warmers and clearers, the secrets
/// vault, `LazyString::fromCallable()`, the test container, the form
/// services (`FormPass` and the services of `form.php`), the
/// property-access, property-info, serializer and validator services (their compiler passes and
/// the services of `property_info.php`, `serializer.php` and `validator.php`; `property_info.cache`, a
/// `PropertyInfoCacheExtractor` over a cache pool of symfony/cache), the
/// `mime_types` service and `AddMimeTypeGuesserPass`, and the `slugger`
/// service's locale (`string_services`), and the CSRF services
/// (`security_csrf_services`), and an empty `Container`.
/// `FrameworkBundle::build()` gives them to the classes its container's
/// registry declares.
pub fn run_time_classes() -> symfony_dependency_injection::class_metadata::ClassRegistry {
    let mut registry = symfony_dependency_injection::class_metadata::ClassRegistry::new();
    symfony_http_kernel::cache_warmer::register_classes(&mut registry);
    command::register_classes(&mut registry);
    symfony_http_kernel::cache_clearer::register_classes(&mut registry);
    cache_warmer::register_classes(&mut registry);
    secrets::register_classes(&mut registry);
    symfony_cache::dependency_injection::register_classes(&mut registry);
    symfony_http_client::dependency_injection::register_classes(&mut registry);
    symfony_messenger::dependency_injection::services::register_classes(&mut registry);
    symfony_mailer::dependency_injection::register_classes(&mut registry);
    symfony_workflow::dependency_injection::services::register_classes(&mut registry);
    symfony_object_mapper::dependency_injection::services::register_classes(&mut registry);
    symfony_scheduler::dependency_injection::services::register_classes(&mut registry);
    symfony_json_streamer::dependency_injection::services::register_classes(&mut registry);
    symfony_notifier::dependency_injection::register_classes(&mut registry);
    symfony_lock::dependency_injection::register_classes(&mut registry);
    php_functions::register_functions(&mut registry);
    console::services::register_classes(&mut registry);
    early_expiration_services::register_classes(&mut registry);
    symfony_type_info::services::register_classes(&mut registry);
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    symfony_console_dependency_injection::register_classes(&mut registry);
    // `console.argument_resolver.map_input` validates with the `validator`
    // service.
    console_map_input_resolver(&mut registry);
    symfony_console_dependency_injection::services::register_traceable_resolvers(
        &mut registry,
        symfony_http_kernel::debug::services::StopwatchObject::of,
    );
    symfony_http_kernel::debug_handlers_listener::register_classes(&mut registry);
    // The debug services (`debug.php`: `debug.stopwatch`,
    // `debug.event_dispatcher`). Not in `request_services`: a registry
    // that records PHP's classes declares `Stopwatch` only when
    // symfony/stopwatch is installed.
    symfony_http_kernel::debug::services::register_classes(&mut registry);
    symfony_http_kernel::log::register_classes(&mut registry);
    symfony_dependency_injection::logger_object::register_classes(&mut registry);
    symfony_dependency_injection::services_resetter::register_classes(&mut registry);
    symfony_dependency_injection::container::register_classes(&mut registry);
    symfony_dependency_injection::reverse_container::register_classes(&mut registry);
    event_listener::register_classes(&mut registry);
    routing::register_classes(&mut registry);
    html_sanitizer_services::register_classes(&mut registry);
    http_services::register_classes(&mut registry);
    caching_http_client_services::register_classes(&mut registry);
    asset_services::register_classes(&mut registry);
    asset_mapper_services::register_classes(&mut registry);
    rate_limiter_services::register_classes(&mut registry);
    request_services::register_classes(&mut registry);
    symfony_dependency_injection::kernel::file_locator::register_classes(&mut registry);
    symfony_dependency_injection::config::run_time::register_classes(&mut registry);
    symfony_dependency_injection::parameter_bag::container_bag_object::register_classes(
        &mut registry,
    );
    test::register_classes(&mut registry);
    symfony_form::dependency_injection::register_classes(&mut registry);
    symfony_property_access::dependency_injection::register_classes(&mut registry);
    symfony_property_info::dependency_injection::register_classes(&mut registry);
    symfony_serializer::dependency_injection::register_classes(&mut registry);
    serializer_error_renderer::register_classes(&mut registry);
    payload_services::register_classes(&mut registry);
    symfony_validator::dependency_injection::register_classes(&mut registry);
    register_property_info_cache(&mut registry);
    symfony_mime::dependency_injection::register_classes(&mut registry);
    string_services::register_classes(&mut registry);
    session_services::register_classes(&mut registry);
    security_csrf_services::register_classes(&mut registry);
    clock_services::register_classes(&mut registry);
    symfony_translation::dependency_injection::register_classes(&mut registry);
    translation::translator_object::register_classes(&mut registry);
    data_collector::router_data_collector::register_classes(&mut registry);
    register_consider_profiler_enabled(&mut registry);
    registry
}

/// `FrameworkBundle::considerProfilerEnabled()`, the factory of the
/// `profiler` service's `enabled` argument: `true` unless `$GLOBALS['app']`
/// is a console `Application` and `--profile` is not given. The port runs
/// no console `Application` from `$GLOBALS`, so it is `true`.
fn register_consider_profiler_enabled(
    registry: &mut symfony_dependency_injection::class_metadata::ClassRegistry,
) {
    use symfony_dependency_injection::class_metadata::{ClassMetadata, MethodMetadata};
    registry.add_implementation(
        ClassMetadata::class("Symfony\\Bundle\\FrameworkBundle\\FrameworkBundle").with_method(
            MethodMetadata::public("considerProfilerEnabled")
                .with_static(true)
                .with_return_type("bool")
                .with_implementation(|_| Ok(Value::Bool(true))),
        ),
    );
}

/// `new PropertyInfoCacheExtractor($propertyInfoExtractor,
/// $cacheItemPool)` (`property_info.cache`, which decorates
/// `property_info` when the kernel is not in debug mode), over the pools
/// symfony/cache's services are.
fn register_property_info_cache(
    registry: &mut symfony_dependency_injection::class_metadata::ClassRegistry,
) {
    use symfony_property_info::dependency_injection::extractor_objects::{
        PROPERTY_INFO_CACHE_EXTRACTOR, construct_property_info_cache_extractor,
    };
    registry.add_implementation(
        symfony_dependency_injection::class_metadata::ClassMetadata::class(
            PROPERTY_INFO_CACHE_EXTRACTOR,
        )
        .with_constructor(|arguments| {
            construct_property_info_cache_extractor(arguments, |pool| {
                symfony_cache::dependency_injection::pool_of(pool)
                    .map(symfony_cache::adapter::SharedAdapter)
            })
        }),
    );
}

/// The constructor of console's `MapInputValueResolver` with
/// symfony/validator's validator, in place of console's (which knows no
/// validator).
fn console_map_input_resolver(
    registry: &mut symfony_dependency_injection::class_metadata::ClassRegistry,
) {
    use std::sync::Arc;

    use symfony_console::argument_resolver::value_resolver::map_input_value_resolver::InputValidator;
    use symfony_console_dependency_injection::services::{
        MAP_INPUT_VALUE_RESOLVER, map_input_value_resolver,
    };
    use symfony_validator::console_input::InputValidatorAdapter;
    use symfony_validator::dependency_injection::validator_services::ValidatorObject;

    let Some(class) = registry.class(MAP_INPUT_VALUE_RESOLVER) else {
        return;
    };
    let class = (*class).clone().with_constructor(|arguments| {
        map_input_value_resolver(arguments, |validator| {
            ValidatorObject::validator_of(validator).map(|validator| {
                Arc::new(InputValidatorAdapter(validator)) as Arc<dyn InputValidator>
            })
        })
    });
    registry.add_class(class);
}
