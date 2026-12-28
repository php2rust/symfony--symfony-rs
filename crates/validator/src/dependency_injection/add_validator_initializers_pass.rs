//! Port of Symfony\Component\Validator\DependencyInjection\AddValidatorInitializersPass.php:
//! gives `validator.builder` the services tagged `validator.initializer`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator DependencyInjection/AddValidatorInitializersPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `class AddValidatorInitializersPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddValidatorInitializersPass;

impl AddValidatorInitializersPass {
    /// `AddValidatorInitializersPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\DependencyInjection\\AddValidatorInitializersPass";

    /// `new AddValidatorInitializersPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for AddValidatorInitializersPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("validator.builder") {
            return Ok(());
        }

        let initializers = PhpArray::list(
            container
                .find_tagged_service_ids("validator.initializer", true)?
                .iter()
                .map(|(id, _)| Value::from(Reference::new(id))),
        );

        container
            .get_definition("validator.builder")?
            .add_method_call("addObjectInitializers", php_array![initializers], false)?;
        Ok(())
    }
}
