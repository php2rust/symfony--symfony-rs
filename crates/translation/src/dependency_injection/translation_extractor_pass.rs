//! Port of Symfony\Component\Translation\DependencyInjection\TranslationExtractorPass.php:
//! an `addExtractor()` call on `translation.extractor` per
//! `translation.extractor` service.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DependencyInjection/TranslationExtractorPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use super::translation_dumper_pass::first_attribute;

/// `class TranslationExtractorPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TranslationExtractorPass;

impl TranslationExtractorPass {
    /// `TranslationExtractorPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Translation\\DependencyInjection\\TranslationExtractorPass";
}

impl CompilerPassInterface for TranslationExtractorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("translation.extractor") {
            return Ok(());
        }

        let definition = container.get_definition("translation.extractor")?;

        for (id, attributes) in container
            .find_tagged_service_ids("translation.extractor", true)?
            .iter()
        {
            // `$attributes[0]['alias'] ?? $id`.
            let alias = match first_attribute(attributes, "alias") {
                Value::Null => Value::from(id.to_string()),
                alias => alias,
            };
            definition.add_method_call(
                "addExtractor",
                PhpArray::list([alias, Value::from(Reference::new(id))]),
                false,
            )?;
        }

        Ok(())
    }
}
