//! Port of Symfony\Component\HttpKernel\DependencyInjection\LoggerPass.php:
//! aliases `Psr\Log\LoggerInterface` to `logger` and registers the
//! default logger when none is defined.
//!
//! `\PHP_SAPI` is the pass's `sapi` (a Rust build has no SAPI; `new()`
//! takes PHP's CLI one, `"cli"`). It is read only in debug mode when the
//! container has no `kernel.runtime_mode.web` parameter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/LoggerPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

const LOGGER_INTERFACE: &str = "Psr\\Log\\LoggerInterface";
const LOGGER: &str = "Symfony\\Component\\HttpKernel\\Log\\Logger";
const REQUEST_STACK: &str = "Symfony\\Component\\HttpFoundation\\RequestStack";

/// `class LoggerPass implements CompilerPassInterface`.
#[derive(Debug, Clone)]
pub struct LoggerPass {
    sapi: String,
}

impl Default for LoggerPass {
    fn default() -> Self {
        Self::new()
    }
}

impl LoggerPass {
    /// `LoggerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\DependencyInjection\\LoggerPass";

    /// `new LoggerPass()`, under the CLI's `PHP_SAPI`.
    pub fn new() -> Self {
        Self::with_sapi("cli")
    }

    /// `new LoggerPass()` under the given `PHP_SAPI`.
    pub fn with_sapi(sapi: impl Into<String>) -> Self {
        Self { sapi: sapi.into() }
    }
}

impl CompilerPassInterface for LoggerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has(LOGGER_INTERFACE) {
            container.set_alias(LOGGER_INTERFACE, "logger")?;
        }

        if container.has("logger") {
            return Ok(());
        }

        let mut debug = container.get_parameter("kernel.debug")?;
        if debug.is_truthy() {
            debug = if container.has_parameter("kernel.runtime_mode.web") {
                container.get_parameter("kernel.runtime_mode.web")?
            } else {
                Value::Bool(!["cli", "phpdbg", "embed"].contains(&self.sapi.as_str()))
            };
        }

        container
            .register("logger", Some(LOGGER))?
            .set_arguments(PhpArray::list([
                Value::Null,
                Value::Null,
                Value::Null,
                Value::from(Reference::new(REQUEST_STACK)),
                debug,
            ]))
            .add_tag(
                "kernel.reset",
                php_array!["method" => "clear", "on_invalid" => "ignore"],
            );
        Ok(())
    }
}
