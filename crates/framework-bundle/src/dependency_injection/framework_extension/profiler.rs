//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerProfilerConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;

use super::php::{get, php_logic, string};
use super::{Ctx, FrameworkExtension};

impl FrameworkExtension {
    /// `registerProfilerConfiguration($config, $container, $loader)`.
    pub(super) fn register_profiler_configuration(
        &self,
        config: &PhpArray,
        ctx: &Ctx,
    ) -> Result<()> {
        if !self.read_config_enabled(
            "profiler",
            ctx,
            &php2rs_compatibility_tools::value::Value::Array(config.clone()),
        )? {
            // this is needed for the WebProfiler to work even if the profiler is disabled
            ctx.c()
                .set_parameter("data_collector.templates", PhpArray::new())?;

            return Ok(());
        }

        ctx.load("profiling.php")?;
        ctx.load("collectors.php")?;

        if self.is_initialized_config_enabled("form")? {
            ctx.load("form_debug.php")?;
        }

        let mut c = ctx.c();
        c.set_parameter(
            "profiler_listener.only_exceptions",
            get(config, "only_exceptions").clone(),
        )?;
        c.set_parameter(
            "profiler_listener.only_main_requests",
            get(config, "only_main_requests").clone(),
        )?;

        // Choose storage class based on the DSN
        let dsn = string(get(config, "dsn"));
        let class = dsn.split(':').next().unwrap_or_default();
        if class != "file" {
            return Err(php_logic(format!(
                "Driver \"{class}\" is not supported for the profiler."
            )));
        }

        c.set_parameter("profiler.storage.dsn", get(config, "dsn").clone())?;

        c.get_definition("profiler")?
            .add_argument(get(config, "collect").clone())
            .add_tag("kernel.reset", php_array!["method" => "reset"]);

        c.get_definition("profiler_listener")?
            .add_argument(get(config, "collect_parameter").clone())
            .add_argument(get(config, "excluded_paths").clone())
            .add_argument(get(config, "excluded_http_codes").clone());

        if !c.get_parameter("kernel.debug")?.is_truthy()
            || !Self::has_console(ctx)
            || !c.has("debug.stopwatch")
        {
            c.remove_definition("console_profiler_listener");
        }

        if !Self::has_console(ctx) {
            c.remove_definition(".data_collector.command");
        }
        Ok(())
    }
}
