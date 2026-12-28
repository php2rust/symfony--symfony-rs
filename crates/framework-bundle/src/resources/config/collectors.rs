//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\collectors.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/collectors.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_iterator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("data_collector.config"),
            Some("Symfony\\Component\\HttpKernel\\DataCollector\\ConfigDataCollector"),
        )?
        .call(
            "setKernel",
            php_array![service("kernel").ignore_on_invalid()],
            false,
        )?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/config.html.twig",
                "id" => "config",
                "priority" => -255,
            ],
        )?;
    services
        .set(
            Some("data_collector.request"),
            Some("Symfony\\Component\\HttpKernel\\DataCollector\\RequestDataCollector"),
        )?
        .args(php_array![
            service(".virtual_request_stack").ignore_on_invalid(),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/request.html.twig",
                "id" => "request",
                "priority" => 335,
            ],
        )?;
    services
        .set(
            Some("data_collector.request.session_collector"),
            Some("Closure"),
        )?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![
            service("data_collector.request"),
            "collectSessionUsage",
        ],])?;
    // public to prevent inlining, made private in CacheCollectorPass
    services
        .set(
            Some("data_collector.cache"),
            Some("Symfony\\Component\\Cache\\DataCollector\\CacheDataCollector"),
        )?
        .public()?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/cache.html.twig",
                "id" => "cache",
                "priority" => 275,
            ],
        )?;
    services
        .set(
            Some("data_collector.ajax"),
            Some("Symfony\\Component\\HttpKernel\\DataCollector\\AjaxDataCollector"),
        )?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/ajax.html.twig",
                "id" => "ajax",
                "priority" => 315,
            ],
        )?;
    services
        .set(
            Some("data_collector.exception"),
            Some("Symfony\\Component\\HttpKernel\\DataCollector\\ExceptionDataCollector"),
        )?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/exception.html.twig",
                "id" => "exception",
                "priority" => 305,
            ],
        )?;
    services
        .set(
            Some("data_collector.events"),
            Some("Symfony\\Component\\HttpKernel\\DataCollector\\EventDataCollector"),
        )?
        .args(php_array![
            tagged_iterator(
                "event_dispatcher.dispatcher",
                Some("name"),
                PhpArray::new(),
                true
            ),
            service(".virtual_request_stack").ignore_on_invalid(),
        ])?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/events.html.twig",
                "id" => "events",
                "priority" => 290,
            ],
        )?;
    services
        .set(
            Some("data_collector.logger"),
            Some("Symfony\\Component\\HttpKernel\\DataCollector\\LoggerDataCollector"),
        )?
        .args(php_array![
            service("logger").ignore_on_invalid(),
            "%kernel.build_dir%/%kernel.container_class%",
            service(".virtual_request_stack").ignore_on_invalid(),
        ])?
        .tag("monolog.logger", php_array!["channel" => "profiler"])?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/logger.html.twig",
                "id" => "logger",
                "priority" => 300,
            ],
        )?;
    services
        .set(
            Some("data_collector.time"),
            Some("Symfony\\Component\\HttpKernel\\DataCollector\\TimeDataCollector"),
        )?
        .args(php_array![
            service("kernel").ignore_on_invalid(),
            service("debug.stopwatch").ignore_on_invalid(),
        ])?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/time.html.twig",
                "id" => "time",
                "priority" => 330,
            ],
        )?;
    services
        .set(
            Some("data_collector.memory"),
            Some("Symfony\\Component\\HttpKernel\\DataCollector\\MemoryDataCollector"),
        )?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/memory.html.twig",
                "id" => "memory",
                "priority" => 325,
            ],
        )?;
    services
        .set(
            Some("data_collector.router"),
            Some("Symfony\\Bundle\\FrameworkBundle\\DataCollector\\RouterDataCollector"),
        )?
        .tag(
            "kernel.event_listener",
            php_array![
                "event" => "kernel.controller",
                "method" => "onKernelController",
            ],
        )?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/router.html.twig",
                "id" => "router",
                "priority" => 285,
            ],
        )?;
    services
        .set(
            Some(".data_collector.command"),
            Some("Symfony\\Component\\Console\\DataCollector\\CommandDataCollector"),
        )?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/command.html.twig",
                "id" => "command",
                "priority" => 335,
            ],
        )?;

    Ok(())
}
