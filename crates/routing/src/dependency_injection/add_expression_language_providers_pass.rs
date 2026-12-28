//! Port of Symfony\Component\Routing\DependencyInjection\AddExpressionLanguageProvidersPass.php:
//! registers the expression language providers (services tagged
//! `routing.expression_language_provider`) on `router.default`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing DependencyInjection/AddExpressionLanguageProvidersPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class AddExpressionLanguageProvidersPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddExpressionLanguageProvidersPass;

impl AddExpressionLanguageProvidersPass {
    /// `AddExpressionLanguageProvidersPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Routing\\DependencyInjection\\AddExpressionLanguageProvidersPass";

    /// `new AddExpressionLanguageProvidersPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for AddExpressionLanguageProvidersPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("router.default") {
            return Ok(());
        }

        let definition = container.find_definition("router.default")?;
        let tagged =
            container.find_tagged_service_ids("routing.expression_language_provider", true)?;
        for id in tagged.keys() {
            definition.add_method_call(
                "addExpressionLanguageProvider",
                PhpArray::list([Value::from(Reference::new(id))]),
                false,
            )?;
        }
        Ok(())
    }
}
