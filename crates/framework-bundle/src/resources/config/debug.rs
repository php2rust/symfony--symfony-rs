//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\debug.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/debug.php

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("debug.event_dispatcher"),
            Some("Symfony\\Component\\HttpKernel\\Debug\\TraceableEventDispatcher"),
        )?
        .decorate(
            Some("event_dispatcher"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service("debug.event_dispatcher.inner"),
            service("debug.stopwatch"),
            service("logger").null_on_invalid(),
            service(".virtual_request_stack").null_on_invalid(),
            service("profiler.is_disabled_state_checker").null_on_invalid(),
        ])?
        .tag("monolog.logger", php_array!["channel" => "event"])?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("debug.controller_resolver"),
            Some("Symfony\\Component\\HttpKernel\\Controller\\TraceableControllerResolver"),
        )?
        .decorate(
            Some("controller_resolver"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service("debug.controller_resolver.inner"),
            service("debug.stopwatch"),
        ])?;
    services
        .set(
            Some("debug.argument_resolver"),
            Some("Symfony\\Component\\HttpKernel\\Controller\\TraceableArgumentResolver"),
        )?
        .decorate(
            Some("argument_resolver"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service("debug.argument_resolver.inner"),
            service("debug.stopwatch"),
        ])?;
    services
        .set(Some("argument_resolver.not_tagged_controller"), Some("Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\NotTaggedControllerValueResolver"))?
        .args(php_array![
            abstract_arg("Controller argument, set in FrameworkExtension"),
        ])?
        .tag("controller.argument_value_resolver", php_array!["priority" => -200])?;
    services
        .set(
            Some("debug.console.argument_resolver"),
            Some("Symfony\\Component\\Console\\ArgumentResolver\\TraceableArgumentResolver"),
        )?
        .decorate(
            Some("console.argument_resolver"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service("debug.console.argument_resolver.inner"),
            service("debug.stopwatch"),
        ])?;

    Ok(())
}
