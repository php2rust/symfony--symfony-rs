//! Port of Symfony\Bundle\FrameworkBundle\DataCollector\RouterDataCollector.php:
//! the http-kernel collector whose guessed route, for a redirect made by
//! `RedirectController`, is the request's `_route`.
//!
//! Upstream: symfony/framework-bundle DataCollector/RouterDataCollector.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_http_foundation::request::Request;
use symfony_http_kernel::controller::Controller;
use symfony_http_kernel::data_collector::RouterDataCollector as BaseRouterDataCollector;
use symfony_http_kernel::profiler::services::{register_collector_class, router_collector_value};

/// `Symfony\Bundle\FrameworkBundle\DataCollector\RouterDataCollector`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\DataCollector\\RouterDataCollector";

/// `Symfony\Bundle\FrameworkBundle\Controller\RedirectController`.
pub const REDIRECT_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\RedirectController";

/// `new RouterDataCollector()`: the base collector with this class's
/// `guessRoute()`.
pub fn router_data_collector() -> BaseRouterDataCollector {
    BaseRouterDataCollector::with_guess_route(Arc::new(guess_route)).with_class(CLASS)
}

/// Declares to `registry` the constructor of the `data_collector.router`
/// service (also the `kernel.controller` listener), and the class to the
/// profiler storages.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_collector_class(
        CLASS,
        Arc::new(|data| {
            let mut collector = router_data_collector();
            collector.base.unserialize(data);
            Box::new(collector)
        }),
    );
    let metadata = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|_| Ok(router_collector_value(router_data_collector())));
    registry.add_class(metadata);
}

/// `guessRoute($request, $controller)`: the request's `_route` for a
/// `RedirectController` (or `[$redirectController, $method]`); `None`
/// gives the parent's.
fn guess_route(request: &Request, controller: &Controller) -> Option<PhpString> {
    let mut controller = controller.callable()?;
    if let Value::Array(callable) = controller {
        controller = callable.values().next()?;
    }

    let is_redirect_controller = match controller {
        Value::Object(object) => object.instance_of(REDIRECT_CONTROLLER),
        _ => false,
    };
    if is_redirect_controller && request.attributes().has("_route") {
        return request
            .attributes()
            .get("_route", Value::Null)
            .to_php_string();
    }

    None
}
