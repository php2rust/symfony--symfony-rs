//! Port of Symfony\Component\PropertyInfo\DependencyInjection\PropertyInfoConstructorPass.php:
//! adds the tagged extractors to the
//! `property_info.constructor_extractor` service, by priority.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info DependencyInjection/PropertyInfoConstructorPass.php

use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `final class PropertyInfoConstructorPass implements
/// CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PropertyInfoConstructorPass;

impl PropertyInfoConstructorPass {
    /// `PropertyInfoConstructorPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\PropertyInfo\\DependencyInjection\\PropertyInfoConstructorPass";

    /// `new PropertyInfoConstructorPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for PropertyInfoConstructorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("property_info.constructor_extractor") {
            return Ok(());
        }
        let definition = container.get_definition("property_info.constructor_extractor")?;

        let list_extractors =
            find_and_sort_tagged_services("property_info.constructor_extractor", container, &[])?;
        definition.replace_argument(0_i64, IteratorArgument::new(list_extractors).to_value())?;
        Ok(())
    }
}
