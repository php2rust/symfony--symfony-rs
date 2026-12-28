//! Port of Symfony\Component\Validator\DependencyInjection\AddValidatorSecurityExpressionLanguageProviderPass.php:
//! gives the validator's expression language the security functions when
//! both components are available.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator DependencyInjection/AddValidatorSecurityExpressionLanguageProviderPass.php

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

const PROVIDER: &str = "security.expression_language_provider";
const LANGUAGE: &str = "validator.expression_language";

/// `class AddValidatorSecurityExpressionLanguageProviderPass implements
/// CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddValidatorSecurityExpressionLanguageProviderPass;

impl AddValidatorSecurityExpressionLanguageProviderPass {
    /// `AddValidatorSecurityExpressionLanguageProviderPass::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\DependencyInjection\\AddValidatorSecurityExpressionLanguageProviderPass";

    /// `new AddValidatorSecurityExpressionLanguageProviderPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for AddValidatorSecurityExpressionLanguageProviderPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has(LANGUAGE) || !container.has(PROVIDER) {
            return Ok(());
        }

        container.find_definition(LANGUAGE)?.add_method_call(
            "registerProvider",
            php_array![Reference::new(PROVIDER)],
            false,
        )?;
        Ok(())
    }
}
