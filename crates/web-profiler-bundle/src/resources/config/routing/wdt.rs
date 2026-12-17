//! Port of Symfony\Bundle\WebProfilerBundle\Resources\config\routing\wdt.php:
//! the web debug toolbar's routes, which an application imports under a
//! prefix (`/_wdt`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Resources/config/routing/wdt.php

use symfony_config::Error as ConfigError;
use symfony_routing::loader::configurator::{AddTrait as _, RouteTrait as _, RoutingConfigurator};

/// `return static function (RoutingConfigurator $routes): void { ... }`.
pub(super) fn configure(routes: &RoutingConfigurator) -> Result<(), ConfigError> {
    routes
        .add("_wdt_stylesheet", "/styles")?
        .controller("web_profiler.controller.profiler::toolbarStylesheetAction")?;
    routes
        .add("_wdt", "/{token}")?
        .controller("web_profiler.controller.profiler::toolbarAction")?;
    Ok(())
}
