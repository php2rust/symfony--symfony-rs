//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TranslationLintCommandPass.php:
//! removes the `lint:translations` command when the translator is not
//! both a `TranslatorInterface` and a `TranslatorBagInterface`.
//!
//! `is_subclass_of()` is answered by the container's class registry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/TranslationLintCommandPass.php

use php_value::Value;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ClassRegistry, ContainerBuilder, Result};

const TRANSLATOR_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatorInterface";
const TRANSLATOR_BAG_INTERFACE: &str = "Symfony\\Component\\Translation\\TranslatorBagInterface";

/// `TranslationLintCommandPass`.
#[derive(Debug, Clone, Default)]
pub struct TranslationLintCommandPass;

impl TranslationLintCommandPass {
    /// `TranslationLintCommandPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\TranslationLintCommandPass";

    /// `new TranslationLintCommandPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `is_subclass_of($class, $parent)` of a resolved class name (`null`
/// gives `false`, with PHP's deprecation for passing it).
fn is_subclass_of(registry: &ClassRegistry, class: &Value, parent: &str) -> bool {
    let Some(class) = class.to_php_string() else {
        return false;
    };
    let class = class.to_string_lossy();
    !class.eq_ignore_ascii_case(parent) && registry.is_a(&class, parent)
}

impl CompilerPassInterface for TranslationLintCommandPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("console.command.translation_lint")
            || !container.has("translator")
        {
            return Ok(());
        }

        let class = container
            .find_definition("translator")?
            .class()
            .map_or(Value::Null, |c| Value::from(c.as_str()));
        let translator_class = container.get_parameter_bag().resolve_value(&class, &[])?;

        let registry = container.class_registry();
        if !is_subclass_of(&registry, &translator_class, TRANSLATOR_INTERFACE)
            || !is_subclass_of(&registry, &translator_class, TRANSLATOR_BAG_INTERFACE)
        {
            container.remove_definition("console.command.translation_lint");
        }
        Ok(())
    }
}
