//! The service definitions of `Resources/config/profiling.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/profiling.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, inline_service, param, service, service_locator,
};

const CONSOLE_PROFILER_LISTENER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\EventListener\\ConsoleProfilerListener";
const FILE_PROFILER_STORAGE: &str = "Symfony\\Component\\HttpKernel\\Profiler\\FileProfilerStorage";
const FRAMEWORK_BUNDLE: &str = "Symfony\\Bundle\\FrameworkBundle\\FrameworkBundle";
const PROFILER: &str = "Symfony\\Component\\HttpKernel\\Profiler\\Profiler";
const PROFILER_LISTENER: &str = "Symfony\\Component\\HttpKernel\\EventListener\\ProfilerListener";
const PROFILER_STATE_CHECKER: &str =
    "Symfony\\Component\\HttpKernel\\Profiler\\ProfilerStateChecker";
const VIRTUAL_REQUEST_STACK: &str = "Symfony\\Component\\HttpKernel\\Debug\\VirtualRequestStack";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("profiler"), Some(PROFILER))?
        .public()?
        .args(php_array![
            service("profiler.storage"),
            service("logger").null_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "profiler"])?
        .tag(
            "container.private",
            php_array!["package" => "symfony/framework-bundle", "version" => "5.4"],
        )?;
    services
        .set(Some("profiler.storage"), Some(FILE_PROFILER_STORAGE))?
        .args(php_array![param("profiler.storage.dsn")])?;
    services
        .set(Some("profiler_listener"), Some(PROFILER_LISTENER))?
        .args(php_array![
            service(".lazy_profiler"),
            service("request_stack"),
            Value::Null,
            param("profiler_listener.only_exceptions"),
            param("profiler_listener.only_main_requests")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "?reset"])?;
    services
        .set(
            Some("console_profiler_listener"),
            Some(CONSOLE_PROFILER_LISTENER),
        )?
        .args(php_array![
            service(".lazy_profiler"),
            service(".virtual_request_stack"),
            service("debug.stopwatch"),
            param("kernel.runtime_mode.cli"),
            service("router").null_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some(".lazy_profiler"), Some(PROFILER))?
        .factory("current")?
        .args(php_array![php_array![service("profiler")]])?
        .lazy(true)?;
    services
        .set(Some(".virtual_request_stack"), Some(VIRTUAL_REQUEST_STACK))?
        .args(php_array![service("request_stack")])?
        .public()?;
    services
        .set(Some("profiler.state_checker"), Some(PROFILER_STATE_CHECKER))?
        .args(php_array![
            service_locator(
                php_array!["profiler" => service("profiler").ignore_on_uninitialized()]
            )?,
            inline_service(Some("bool"))
                .factory(php_array![FRAMEWORK_BUNDLE, "considerProfilerEnabled"])?
        ])?;
    services
        .set(Some("profiler.is_disabled_state_checker"), Some("Closure"))?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![
            service("profiler.state_checker"),
            "isProfilerDisabled"
        ]])?;

    Ok(())
}
