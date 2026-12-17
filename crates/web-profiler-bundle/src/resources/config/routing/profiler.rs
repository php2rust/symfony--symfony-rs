//! Port of Symfony\Bundle\WebProfilerBundle\Resources\config\routing\profiler.php:
//! the profiler's routes, which an application imports under a prefix
//! (`/_profiler`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Resources/config/routing/profiler.php

use symfony_config::Error as ConfigError;
use symfony_routing::loader::configurator::{AddTrait as _, RouteTrait as _, RoutingConfigurator};

/// The routes: name, path and controller.
const ROUTES: &[(&str, &str, &str)] = &[
    (
        "_profiler_home",
        "/",
        "web_profiler.controller.profiler::homeAction",
    ),
    (
        "_profiler_search",
        "/search",
        "web_profiler.controller.profiler::searchAction",
    ),
    (
        "_profiler_search_bar",
        "/search_bar",
        "web_profiler.controller.profiler::searchBarAction",
    ),
    (
        "_profiler_phpinfo",
        "/phpinfo",
        "web_profiler.controller.profiler::phpinfoAction",
    ),
    (
        "_profiler_xdebug",
        "/xdebug",
        "web_profiler.controller.profiler::xdebugAction",
    ),
    (
        "_profiler_font",
        "/font/{fontName}.woff2",
        "web_profiler.controller.profiler::fontAction",
    ),
    (
        "_profiler_search_results",
        "/{token}/search/results",
        "web_profiler.controller.profiler::searchResultsAction",
    ),
    (
        "_profiler_open_file",
        "/open",
        "web_profiler.controller.profiler::openAction",
    ),
    (
        "_profiler",
        "/{token}",
        "web_profiler.controller.profiler::panelAction",
    ),
    (
        "_profiler_router",
        "/{token}/router",
        "web_profiler.controller.router::panelAction",
    ),
    (
        "_profiler_exception",
        "/{token}/exception",
        "web_profiler.controller.exception_panel::body",
    ),
    (
        "_profiler_exception_css",
        "/{token}/exception.css",
        "web_profiler.controller.exception_panel::stylesheet",
    ),
];

/// `return static function (RoutingConfigurator $routes): void { ... }`.
pub(super) fn configure(routes: &RoutingConfigurator) -> Result<(), ConfigError> {
    for &(name, path, controller) in ROUTES {
        routes.add(name, path)?.controller(controller)?;
    }
    Ok(())
}
