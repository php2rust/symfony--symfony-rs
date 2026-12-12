//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\AddExpressionLanguageProvidersPass.php:
//! registers the `security.expression_language_provider` services in the
//! security expression language.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/AddExpressionLanguageProvidersPass.php

use php_value::PhpArray;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::pass;
use crate::dependency_injection::security_extension::ref_value;

pass!(
    /// `class AddExpressionLanguageProvidersPass implements CompilerPassInterface`.
    AddExpressionLanguageProvidersPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\AddExpressionLanguageProvidersPass"
);

impl CompilerPassInterface for AddExpressionLanguageProvidersPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.has("security.expression_language") {
            let definition = container.find_definition("security.expression_language")?;
            let ids =
                container.find_tagged_service_ids("security.expression_language_provider", true)?;
            for id in ids.keys() {
                definition.add_method_call(
                    "registerProvider",
                    PhpArray::list([ref_value(id)]),
                    false,
                )?;
            }
        }

        if !container.has_definition("cache.system") {
            container.remove_definition("cache.security_expression_language");
            container.remove_definition("cache.security_is_granted_attribute_expression_language");
        }
        Ok(())
    }
}
