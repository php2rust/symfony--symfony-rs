//! Port of Symfony\Component\Translation\DependencyInjection\TranslationDumperPass.php:
//! an `addDumper()` call on `translation.writer` per `translation.dumper`
//! service.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DependencyInjection/TranslationDumperPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class TranslationDumperPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TranslationDumperPass;

impl TranslationDumperPass {
    /// `TranslationDumperPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Translation\\DependencyInjection\\TranslationDumperPass";
}

/// `$attributes[0][$name]`, null when it is not set.
pub(crate) fn first_attribute(attributes: &PhpArray, name: &str) -> Value {
    match attributes.get(&Key::Int(0)) {
        Some(Value::Array(first)) => first.get(&Key::from(name)).cloned().unwrap_or_default(),
        _ => Value::Null,
    }
}

impl CompilerPassInterface for TranslationDumperPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("translation.writer") {
            return Ok(());
        }

        let definition = container.get_definition("translation.writer")?;

        for (id, attributes) in container
            .find_tagged_service_ids("translation.dumper", true)?
            .iter()
        {
            definition.add_method_call(
                "addDumper",
                PhpArray::list([
                    first_attribute(attributes, "alias"),
                    Value::from(Reference::new(id)),
                ]),
                false,
            )?;
        }

        Ok(())
    }
}
