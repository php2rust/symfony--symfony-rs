//! Port of
//! Symfony\Component\Translation\DependencyInjection\RemoveMissingDependenciesPass.php:
//! the locales of the providers, merged with the enabled locales.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DependencyInjection/RemoveMissingDependenciesPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::bundle_support::config::{merge, unique_values};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

const PROVIDER_LOCALES: &str = ".translator.provider_locales";

/// `RemoveMissingDependenciesPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveMissingDependenciesPass;

impl RemoveMissingDependenciesPass {
    /// `RemoveMissingDependenciesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Translation\\DependencyInjection\\RemoveMissingDependenciesPass";

    /// `new RemoveMissingDependenciesPass()`.
    pub const fn new() -> Self {
        Self
    }
}

fn locales(container: &ContainerBuilder, parameter: &str) -> Result<PhpArray> {
    Ok(container
        .get_parameter(parameter)?
        .as_array()
        .cloned()
        .unwrap_or_default())
}

impl CompilerPassInterface for RemoveMissingDependenciesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_parameter(PROVIDER_LOCALES) {
            return Ok(());
        }

        // the enabled locales come from another extension, so they can only be read now
        let enabled_locales = if container.has_parameter("kernel.enabled_locales") {
            locales(container, "kernel.enabled_locales")?
        } else {
            PhpArray::new()
        };
        let locales = Value::Array(unique_values(&merge(
            &enabled_locales,
            &locales(container, PROVIDER_LOCALES)?,
        )));
        container.get_parameter_bag_mut().remove(PROVIDER_LOCALES)?;

        container
            .get_definition("translation.provider_collection_factory")?
            .replace_argument(1, locales.clone())?;

        for (id, argument) in [
            ("console.command.translation_pull", 5),
            ("console.command.translation_push", 3),
        ] {
            if container.has_definition(id) {
                container
                    .get_definition(id)?
                    .replace_argument(argument, locales.clone())?;
            }
        }
        Ok(())
    }
}
