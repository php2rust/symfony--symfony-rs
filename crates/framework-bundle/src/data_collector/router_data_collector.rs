//! Port of Symfony\Bundle\FrameworkBundle\DataCollector\RouterDataCollector.php:
//! the http-kernel collector whose guessed route, for a redirect made by
//! `RedirectController`, is the request's `_route`.
//!
//! Upstream: symfony/framework-bundle DataCollector/RouterDataCollector.php

use std::sync::Arc;

use php_value::{PhpString, Value};
use symfony_http_foundation::request::Request;
use symfony_http_kernel::controller::Controller;
use symfony_http_kernel::data_collector::RouterDataCollector as BaseRouterDataCollector;

/// `Symfony\Bundle\FrameworkBundle\Controller\RedirectController`.
pub const REDIRECT_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\RedirectController";

/// `new RouterDataCollector()`: the base collector with this class's
/// `guessRoute()`.
pub fn router_data_collector() -> BaseRouterDataCollector {
    BaseRouterDataCollector::with_guess_route(Arc::new(guess_route))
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
