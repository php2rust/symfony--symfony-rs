//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\profiling.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/profiling.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, inline_service, param, service, service_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("profiler"),
            Some("Symfony\\Component\\HttpKernel\\Profiler\\Profiler"),
        )?
        .public()?
        .args(php_array![
            service("profiler.storage"),
            service("logger").null_on_invalid(),
        ])?
        .tag("monolog.logger", php_array!["channel" => "profiler"])?
        .tag(
            "container.private",
            php_array![
                "package" => "symfony/framework-bundle",
                "version" => "5.4",
            ],
        )?;
    services
        .set(
            Some("profiler.storage"),
            Some("Symfony\\Component\\HttpKernel\\Profiler\\FileProfilerStorage"),
        )?
        .args(php_array![param("profiler.storage.dsn")])?;
    services
        .set(
            Some("profiler_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\ProfilerListener"),
        )?
        .args(php_array![
            service("profiler"),
            service("request_stack"),
            Value::Null,
            param("profiler_listener.only_exceptions"),
            param("profiler_listener.only_main_requests"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "?reset"])?;
    services
        .set(
            Some("console_profiler_listener"),
            Some("Symfony\\Bundle\\FrameworkBundle\\EventListener\\ConsoleProfilerListener"),
        )?
        .args(php_array![
            service(".lazy_profiler"),
            service(".virtual_request_stack"),
            service("debug.stopwatch"),
            param("kernel.runtime_mode.cli"),
            service("router").null_on_invalid(),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some(".lazy_profiler"),
            Some("Symfony\\Component\\HttpKernel\\Profiler\\Profiler"),
        )?
        .factory("current")?
        .args(php_array![php_array![service("profiler")]])?
        .lazy(true)?;
    services
        .set(
            Some(".virtual_request_stack"),
            Some("Symfony\\Component\\HttpKernel\\Debug\\VirtualRequestStack"),
        )?
        .args(php_array![service("request_stack")])?
        .public()?;
    services
        .set(
            Some("profiler.state_checker"),
            Some("Symfony\\Component\\HttpKernel\\Profiler\\ProfilerStateChecker"),
        )?
        .args(php_array![
            service_locator(php_array![
                "profiler" => service("profiler").ignore_on_uninitialized(),
            ])?,
            inline_service(Some("bool")).factory(php_array![
                "Symfony\\Bundle\\FrameworkBundle\\FrameworkBundle",
                "considerProfilerEnabled",
            ])?,
        ])?;
    services
        .set(Some("profiler.is_disabled_state_checker"), Some("Closure"))?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![
            service("profiler.state_checker"),
            "isProfilerDisabled",
        ],])?;

    Ok(())
}
