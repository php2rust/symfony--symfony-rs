//! Port of Symfony\Bundle\DebugBundle\Resources\config\services.php: the
//! dump collector and listener, the cloner and dumpers, the dump server
//! and its connection, and the `server:dump` and `server:log` commands.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/debug-bundle Resources/config/services.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, inline_service, param, service,
};

use crate::services::{
    CLI_CONTEXT_PROVIDER, CLI_DESCRIPTOR, CLI_DUMPER, CONNECTION, CONTEXTUALIZED_DUMPER,
    DUMP_DATA_COLLECTOR, DUMP_EXTENSION, DUMP_LISTENER, DUMP_SERVER, HTML_DESCRIPTOR, HTML_DUMPER,
    REQUEST_CONTEXT_PROVIDER, SERVER_DUMP_COMMAND, SERVER_LOG_COMMAND, SOURCE_CONTEXT_PROVIDER,
    VAR_CLONER,
};

/// `inline_service(SourceContextProvider::class)->args([...])`.
fn source_context_provider() -> Result<Value> {
    Ok(inline_service(Some(SOURCE_CONTEXT_PROVIDER))
        .args(php_array![
            param("kernel.charset"),
            param("kernel.project_dir"),
            service("debug.file_link_formatter").null_on_invalid(),
        ])?
        .into())
}

/// `return static function (ContainerConfigurator $container) { ... }`;
/// `console_formatter` is `class_exists(ConsoleFormatter::class) &&
/// interface_exists(FormatterInterface::class)`.
#[expect(
    clippy::too_many_lines,
    reason = "one service file, ported statement by statement"
)]
pub(super) fn configure(container: &ContainerConfigurator, console_formatter: bool) -> Result<()> {
    container
        .parameters()
        .set("env(VAR_DUMPER_SERVER)", "127.0.0.1:9912")?;

    let services = container.services()?;
    services
        .set(Some("twig.extension.dump"), Some(DUMP_EXTENSION))?
        .args(php_array![
            service("var_dumper.cloner"),
            service("var_dumper.html_dumper"),
        ])?
        .tag("twig.extension", PhpArray::new())?;

    services
        .set(Some("data_collector.dump"), Some(DUMP_DATA_COLLECTOR))?
        .public()?
        .args(php_array![
            service("debug.stopwatch").ignore_on_invalid(),
            service("debug.file_link_formatter").ignore_on_invalid(),
            param("kernel.charset"),
            service(".virtual_request_stack"),
            // var_dumper.cli_dumper or var_dumper.server_connection when
            // debug.dump_destination is set
            Value::Null,
            param("kernel.runtime_mode.web"),
        ])?
        .tag(
            "data_collector",
            php_array![
                "id" => "dump",
                "template" => "@Debug/Profiler/dump.html.twig",
                "priority" => 240,
            ],
        )?;

    services
        .set(Some(".lazy.data_collector.dump"), Some(DUMP_DATA_COLLECTOR))?
        .factory("current")?
        .args(php_array![php_array![service("data_collector.dump")]])?
        .lazy(true)?;

    services
        .set(Some("debug.dump_listener"), Some(DUMP_LISTENER))?
        .args(php_array![
            service("var_dumper.cloner"),
            service("var_dumper.cli_dumper"),
            Value::Null,
            service(".lazy.data_collector.dump"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    services
        .set(Some("var_dumper.cloner"), Some(VAR_CLONER))?
        .public()?;

    services
        .set(Some("var_dumper.cli_dumper"), Some(CLI_DUMPER))?
        .args(php_array![
            Value::Null, // debug.dump_destination,
            param("kernel.charset"),
            0, // flags
        ])?;

    services
        .set(
            Some("var_dumper.contextualized_cli_dumper"),
            Some(CONTEXTUALIZED_DUMPER),
        )?
        .decorate(
            Some("var_dumper.cli_dumper"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service("var_dumper.contextualized_cli_dumper.inner"),
            php_array!["source" => source_context_provider()?],
        ])?;

    services
        .set(Some("var_dumper.html_dumper"), Some(HTML_DUMPER))?
        .args(php_array![
            Value::Null,
            param("kernel.charset"),
            0, // flags
        ])?
        .call(
            "setDisplayOptions",
            php_array![php_array![
                "fileLinkFormat" => service("debug.file_link_formatter").ignore_on_invalid(),
            ]],
            false,
        )?;

    services
        .set(Some("var_dumper.server_connection"), Some(CONNECTION))?
        .args(php_array![
            "", // server host
            php_array![
                "source" => source_context_provider()?,
                "request" => Value::from(
                    inline_service(Some(REQUEST_CONTEXT_PROVIDER))
                        .args(php_array![service("request_stack")])?,
                ),
                "cli" => inline_service(Some(CLI_CONTEXT_PROVIDER)),
            ],
        ])?;

    services
        .set(Some("var_dumper.dump_server"), Some(DUMP_SERVER))?
        .args(php_array![
            "", // server host
            service("logger").null_on_invalid(),
        ])?
        .tag("monolog.logger", php_array!["channel" => "debug"])?;

    services
        .set(
            Some("var_dumper.command.server_dump"),
            Some(SERVER_DUMP_COMMAND),
        )?
        .args(php_array![
            service("var_dumper.dump_server"),
            php_array![
                "cli" => Value::from(
                    inline_service(Some(CLI_DESCRIPTOR))
                        .args(php_array![service("var_dumper.contextualized_cli_dumper.inner")])?,
                ),
                "html" => Value::from(
                    inline_service(Some(HTML_DESCRIPTOR))
                        .args(php_array![service("var_dumper.html_dumper")])?,
                ),
            ],
        ])?
        .tag("console.command", PhpArray::new())?;

    services.set(Some("monolog.command.server_log"), Some(SERVER_LOG_COMMAND))?;

    if console_formatter {
        container
            .services()?
            .get("monolog.command.server_log")?
            .tag("console.command", PhpArray::new())?;
    }
    Ok(())
}
