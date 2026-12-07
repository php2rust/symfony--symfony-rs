//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\ErrorLoggerCompilerPass.php:
//! the error handler configurator logs to Monolog's `php` and
//! `deprecation` channels when they exist.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/ErrorLoggerCompilerPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `ErrorLoggerCompilerPass`.
#[derive(Debug, Clone, Default)]
pub struct ErrorLoggerCompilerPass;

impl ErrorLoggerCompilerPass {
    /// `ErrorLoggerCompilerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\ErrorLoggerCompilerPass";

    /// `new ErrorLoggerCompilerPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for ErrorLoggerCompilerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("debug.error_handler_configurator") {
            return Ok(());
        }

        let definition = container.get_definition("debug.error_handler_configurator")?;
        if container.has_definition("monolog.logger.php") && !definition.argument(0)?.is_null() {
            definition.replace_argument(0, Reference::new("monolog.logger.php"))?;
        }
        if container.has_definition("monolog.logger.deprecation") {
            definition.replace_argument(5, Reference::new("monolog.logger.deprecation"))?;
        }
        Ok(())
    }
}
