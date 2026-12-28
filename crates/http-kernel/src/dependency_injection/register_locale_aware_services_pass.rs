//! Port of Symfony\Component\HttpKernel\DependencyInjection\RegisterLocaleAwareServicesPass.php:
//! gives the locale-aware listener the `kernel.locale_aware` services,
//! or removes it when there are none.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/RegisterLocaleAwareServicesPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class RegisterLocaleAwareServicesPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegisterLocaleAwareServicesPass;

impl RegisterLocaleAwareServicesPass {
    /// `RegisterLocaleAwareServicesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\DependencyInjection\\RegisterLocaleAwareServicesPass";

    /// `new RegisterLocaleAwareServicesPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RegisterLocaleAwareServicesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("locale_aware_listener") {
            return Ok(());
        }

        let tagged = container.find_tagged_service_ids("kernel.locale_aware", false)?;
        let services: Vec<Value> = tagged
            .keys()
            .map(|id| Value::from(Reference::new(id)))
            .collect();

        if services.is_empty() {
            container.remove_definition("locale_aware_listener");

            return Ok(());
        }

        container
            .get_definition("locale_aware_listener")?
            .set_argument(
                0,
                Value::from(IteratorArgument::new(PhpArray::list(services))),
            );
        Ok(())
    }
}
