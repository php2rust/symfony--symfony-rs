//! The service definitions of `Resources/config/toolbar.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Resources/config/toolbar.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, lazy_proxy, param, service,
};

const WEB_DEBUG_TOOLBAR_LISTENER: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\EventListener\\WebDebugToolbarListener";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("web_profiler.debug_toolbar"),
            Some(WEB_DEBUG_TOOLBAR_LISTENER),
        )?
        .args(php_array![
            lazy_proxy("twig", PhpArray::new()),
            param("web_profiler.debug_toolbar.intercept_redirects"),
            param("web_profiler.debug_toolbar.mode"),
            service("router").ignore_on_invalid(),
            abstract_arg(concat!(
                "paths that should be excluded from the AJAX requests shown ",
                "in the toolbar"
            )),
            service("web_profiler.csp.handler"),
            service("data_collector.dump").ignore_on_invalid(),
            abstract_arg("whether to replace toolbar on AJAX requests or not")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
