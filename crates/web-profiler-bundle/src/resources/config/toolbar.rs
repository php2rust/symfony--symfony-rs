//! Port of Symfony\Bundle\WebProfilerBundle\Resources\config\toolbar.php:
//! the `web_profiler.debug_toolbar` listener.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Resources/config/toolbar.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};

use crate::event_listener::web_debug_toolbar_listener::CLASS;

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .services()?
        .set(Some("web_profiler.debug_toolbar"), Some(CLASS))?
        .args(php_array![
            service("twig"),
            param("web_profiler.debug_toolbar.intercept_redirects"),
            param("web_profiler.debug_toolbar.mode"),
            service("router").ignore_on_invalid(),
            abstract_arg(
                "paths that should be excluded from the AJAX requests shown in the toolbar"
            ),
            service("web_profiler.csp.handler"),
            service("data_collector.dump").ignore_on_invalid(),
            abstract_arg("whether to replace toolbar on AJAX requests or not"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    Ok(())
}
