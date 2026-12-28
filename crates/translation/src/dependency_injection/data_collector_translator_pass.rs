//! Port of Symfony\Component\Translation\DependencyInjection\DataCollectorTranslatorPass.php:
//! removes the translation data collector when the translator is no
//! `TranslatorBagInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation DependencyInjection/DataCollectorTranslatorPass.php

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::TRANSLATOR_BAG_INTERFACE;

/// `class DataCollectorTranslatorPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DataCollectorTranslatorPass;

impl DataCollectorTranslatorPass {
    /// `DataCollectorTranslatorPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Translation\\DependencyInjection\\DataCollectorTranslatorPass";
}

/// `is_subclass_of($class, $parent)`: a subclass or an implementation,
/// not the class itself.
pub(crate) fn is_subclass_of(container: &ContainerBuilder, class: &str, parent: &str) -> bool {
    let class = class.trim_start_matches('\\');
    !class.eq_ignore_ascii_case(parent) && container.class_registry().is_a(class, parent)
}

impl CompilerPassInterface for DataCollectorTranslatorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("translator") {
            return Ok(());
        }

        let class = container.find_definition("translator")?.class();
        let translator_class = container
            .get_parameter_bag()
            .resolve_value(&class.map_or(Value::Null, Value::from), &[])?
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned());

        if !is_subclass_of(container, &translator_class, TRANSLATOR_BAG_INTERFACE) {
            container.remove_definition("translator.data_collector");
            container.remove_definition("data_collector.translation");
        }

        Ok(())
    }
}
