//! Port of Symfony\Component\PropertyInfo\DependencyInjection\PropertyInfoPass.php:
//! adds the tagged extractors to the `property_info` service, by
//! priority.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info DependencyInjection/PropertyInfoPass.php

use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, find_and_sort_tagged_services,
};
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `class PropertyInfoPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PropertyInfoPass;

impl PropertyInfoPass {
    /// `PropertyInfoPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\PropertyInfo\\DependencyInjection\\PropertyInfoPass";

    /// `new PropertyInfoPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for PropertyInfoPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("property_info") {
            return Ok(());
        }

        let definition = container.get_definition("property_info")?;

        let list_extractors =
            find_and_sort_tagged_services("property_info.list_extractor", container, &[])?;
        definition.replace_argument(0_i64, IteratorArgument::new(list_extractors).to_value())?;

        let type_extractors =
            find_and_sort_tagged_services("property_info.type_extractor", container, &[])?;
        definition.replace_argument(1_i64, IteratorArgument::new(type_extractors).to_value())?;

        let description_extractors =
            find_and_sort_tagged_services("property_info.description_extractor", container, &[])?;
        definition.replace_argument(
            2_i64,
            IteratorArgument::new(description_extractors).to_value(),
        )?;

        let access_extractors =
            find_and_sort_tagged_services("property_info.access_extractor", container, &[])?;
        definition.replace_argument(3_i64, IteratorArgument::new(access_extractors).to_value())?;

        let initializable_extractors =
            find_and_sort_tagged_services("property_info.initializable_extractor", container, &[])?;
        definition.set_argument(
            4_i64,
            IteratorArgument::new(initializable_extractors).to_value(),
        );

        let name_extractors =
            find_and_sort_tagged_services("property_info.name_extractor", container, &[])?;
        definition.set_argument(5_i64, IteratorArgument::new(name_extractors).to_value());
        Ok(())
    }
}
