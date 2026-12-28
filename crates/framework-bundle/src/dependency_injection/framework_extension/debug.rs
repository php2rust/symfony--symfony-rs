//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerDebugConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::EnvClosureArgument;
use symfony_dependency_injection::{Alias, Reference, Result};

use super::php::{get, string};
use super::{Ctx, FrameworkExtension, definition};

const STOPWATCH: &str = "Symfony\\Component\\Stopwatch\\Stopwatch";
const DEBUG_PROCESSOR: &str = "Symfony\\Component\\HttpKernel\\Log\\DebugLoggerConfigurator";
const DEBUG_LOG_PROCESSOR: &str = "Symfony\\Bridge\\Monolog\\Processor\\DebugProcessor";

/// `registerDebugConfiguration($config, $container, $loader)`.
pub(super) fn register_debug_configuration(config: &PhpArray, ctx: &Ctx) -> Result<()> {
    ctx.load("debug_prod.php")?;

    {
        let c = ctx.c();
        if c.has_parameter("kernel.runtime_mode.web") {
            let web_mode = c
                .get_parameter_bag()
                .resolve_value(&Value::from("%kernel.runtime_mode.web%"), &[])?;
            if matches!(web_mode, Value::String(_)) {
                // read the env var only when a console event needs it, not on every web request
                c.get_definition("debug.debug_handlers_listener")?
                    .replace_argument(
                        1,
                        EnvClosureArgument::new(string(&web_mode), Value::Null, false)?,
                    )?;
            }
        }
    }

    let debug = ctx.debug()?;
    let stopwatch = ctx.classes.class_exists(STOPWATCH);

    {
        let mut c = ctx.c();
        if stopwatch {
            c.register("debug.stopwatch", Some(STOPWATCH))?
                .add_argument(true)
                .set_public(debug)
                .add_tag("kernel.reset", php_array!["method" => "reset"]);
            c.set_alias(STOPWATCH, Alias::new("debug.stopwatch", false))?;
        }

        if debug && !c.has_parameter("debug.container.dump") {
            c.set_parameter(
                "debug.container.dump",
                "%kernel.build_dir%/%kernel.container_class%.xml",
            )?;
        }
    }

    if debug && stopwatch {
        ctx.load("debug.php")?;

        if !FrameworkExtension::has_console(ctx) {
            ctx.c().remove_definition("debug.console.argument_resolver");
        }
    }

    let mut c = ctx.c();
    let definition_ = c.find_definition("debug.error_handler_configurator")?;

    match get(config, "log") {
        Value::Null if debug => {}
        Value::Null | Value::Bool(false) => {
            definition_.replace_argument(0, Value::Null)?;
        }
        Value::Bool(true) => {}
        log => {
            definition_.replace_argument(1, log.clone())?;
        }
    }

    let throw = get(config, "throw");
    if !(throw.is_truthy() || (throw.is_null() && debug)) {
        c.set_parameter("debug.error_handler.throw_at", 0)?;
    }

    if debug && ctx.classes.class_exists(DEBUG_LOG_PROCESSOR) {
        let processor = definition(DEBUG_LOG_PROCESSOR);
        processor.add_argument(Reference::new(".virtual_request_stack"));
        processor.add_tag("kernel.reset", php_array!["method" => "reset"]);
        c.set_definition("debug.log_processor", processor)?;

        c.register("debug.debug_logger_configurator", Some(DEBUG_PROCESSOR))?
            .set_arguments(PhpArray::list([
                Value::from(Reference::new("debug.log_processor")),
                Value::from("%kernel.runtime_mode.web%"),
            ]));
    }
    Ok(())
}
